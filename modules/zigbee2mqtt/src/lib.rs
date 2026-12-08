//! Zigbee devices through Zigbee2MQTT. Breezone connects to the WebSocket of its web interface
//! (`ws://host:8080/api`), which tells what MQTT would, without the base topic: `bridge/info`,
//! `bridge/devices`, then each device under its name; a command is published the same way
//! (`<name>/set`). Breezone itself talks no MQTT.

mod exposes;

use breezone_module_sdk::{host, json, module, serde_json, Described, Driver, Error, Found, Result, State, Value};
use exposes::{Device, Part};
use std::cell::RefCell;
use std::collections::HashMap;

const BRIDGE: &str = "bridge";
/// How long the network stays open to new devices (the duration the trait tells).
const PAIRING_S: u32 = 60;
/// Without any message this long, the connection is opened again (it may be dead).
const QUIET_S: i64 = 900;
const FIRST_MS: u32 = 10_000;
/// Once the list is there, how long a silence ends what Zigbee2MQTT sends on connecting.
const SETTLE_MS: u32 = 500;

#[derive(Default)]
struct Network {
    devices: Vec<Device>,
    /// How many Zigbee devices (each may make several Breezone devices).
    count: usize,
    published: HashMap<String, State>,
    version: Option<String>,
    pairing: bool,
    listed: bool,
    nodes: Vec<Value>,
    links: Vec<Value>,
    scanning: bool,
    scanned_at: Option<i64>,
}

impl Network {
    /// Takes one message in; true when something changed. Presses are told as they come.
    fn take(&mut self, data: &[u8]) -> bool {
        let Ok(message) = serde_json::from_slice::<Value>(data) else { return false };
        let (Some(topic), payload) = (message["topic"].as_str(), &message["payload"]) else { return false };
        match topic {
            "bridge/info" => {
                self.version = payload["version"].as_str().map(str::to_string);
                let pairing = payload["permit_join"] == true;
                std::mem::replace(&mut self.pairing, pairing) != pairing
            }
            "bridge/devices" => {
                let list = payload.as_array().map(Vec::as_slice).unwrap_or_default();
                self.devices = list.iter().flat_map(exposes::devices_of).collect();
                self.count = list.iter().filter(|d| d["type"] != "Coordinator").count();
                self.listed = true;
                true
            }
            "bridge/response/networkmap" => {
                self.scanning = false;
                if payload["status"] == "ok" {
                    (self.nodes, self.links) = mesh(&payload["data"]["value"]);
                    self.scanned_at = Some(host::now());
                }
                true
            }
            topic => {
                if !self.devices.iter().any(|d| d.topic == topic) {
                    return false;
                }
                let Some(values) = payload.as_object() else { return false };
                // A press is an event, not a value to keep.
                if let Some(action) = values.get("action").and_then(Value::as_str) {
                    self.pressed(topic, action);
                }
                let kept = self.published.entry(topic.to_string()).or_default();
                let mut changed = false;
                for (k, v) in values {
                    changed |= kept.insert(k.clone(), v.clone()).as_ref() != Some(v);
                }
                changed
            }
        }
    }

    fn pressed(&self, topic: &str, action: &str) {
        for device in self.devices.iter().filter(|d| d.topic == topic) {
            for part in &device.parts {
                if let Part::Buttons(actions) = part {
                    if let Some((_, button, press)) = actions.iter().find(|(value, ..)| value == action) {
                        host::pressed(&device.reference, *button, press);
                    }
                }
            }
        }
    }

    fn states(&self) -> Vec<(String, State)> {
        let mut bridge = State::new();
        bridge.insert("pairing".into(), json!(self.pairing));
        bridge.insert("devices".into(), json!(self.count));
        bridge.insert("nodes".into(), json!(self.nodes));
        bridge.insert("links".into(), json!(self.links));
        bridge.insert("scanning".into(), json!(self.scanning));
        if let Some(at) = self.scanned_at {
            bridge.insert("scanned_at".into(), json!(at));
        }
        let empty = State::new();
        std::iter::once((BRIDGE.to_string(), bridge))
            .chain(self.devices.iter().filter_map(|d| Some((d.reference.clone(), d.state(self.published.get(&d.topic).unwrap_or(&empty))?))))
            .collect()
    }
}

/// The raw network map, without any name: Breezone shows those the user may see.
fn mesh(map: &Value) -> (Vec<Value>, Vec<Value>) {
    let list = |key: &str| map[key].as_array().map(Vec::as_slice).unwrap_or_default();
    let nodes = list("nodes")
        .iter()
        .map(|n| {
            let role = match n["type"].as_str() {
                Some("Coordinator") => "hub",
                Some("Router") => "router",
                _ => "end",
            };
            let online = !n["failed"].as_array().is_some_and(|f| !f.is_empty());
            json!({"id": n["ieeeAddr"], "ref": n["ieeeAddr"], "role": role, "network": "zigbee", "online": online})
        })
        .collect();
    // Each side of a link may tell it: the best of the two is kept.
    let mut best: std::collections::BTreeMap<(&str, &str), u64> = Default::default();
    for link in list("links") {
        let (Some(a), Some(b)) = (link["source"]["ieeeAddr"].as_str(), link["target"]["ieeeAddr"].as_str()) else { continue };
        let quality = best.entry(if a < b { (a, b) } else { (b, a) }).or_default();
        *quality = (*quality).max(link["linkquality"].as_u64().unwrap_or(0));
    }
    let links = best
        .into_iter()
        .map(|((a, b), quality)| {
            let strength = match quality {
                100.. => "strong",
                50.. => "medium",
                _ => "weak",
            };
            json!({"source": a, "target": b, "strength": strength, "quality": quality})
        })
        .collect();
    (nodes, links)
}

pub struct Zigbee2Mqtt {
    url: String,
    /// The subscription and when it last said something.
    connection: RefCell<Option<(u32, i64)>>,
    network: RefCell<Network>,
}

impl Zigbee2Mqtt {
    fn connect(&self) -> Result<u32> {
        if let Some((subscription, heard)) = *self.connection.borrow() {
            if host::now() - heard < QUIET_S {
                return Ok(subscription);
            }
        }
        self.close();
        let subscription = host::subscribe(&self.url)?;
        let mut network = Network::default();
        let mut wait = FIRST_MS;
        // Bounded: a busy network never falls silent.
        for _ in 0..2000 {
            match host::receive(subscription, wait) {
                Ok(data) => {
                    network.take(&data);
                    if network.listed {
                        wait = SETTLE_MS;
                    }
                }
                Err(_) => break,
            }
        }
        if !network.listed {
            host::unsubscribe(subscription);
            return Err(Error::Unreachable("Zigbee2MQTT did not give its devices (address, token?)".into()));
        }
        *self.network.borrow_mut() = network;
        *self.connection.borrow_mut() = Some((subscription, host::now()));
        Ok(subscription)
    }

    fn publish(&self, topic: &str, payload: Value) -> Result<()> {
        let message = json!({"topic": topic, "payload": payload}).to_string();
        let subscription = self.connect()?;
        if host::send(subscription, message.as_bytes()).is_ok() {
            return Ok(());
        }
        self.close();
        host::send(self.connect()?, message.as_bytes())
    }
}

/// `host`, `host:port` or the address of the web interface, to the address of its WebSocket.
fn websocket(host: &str, token: Option<&str>) -> Option<String> {
    let (scheme, rest) = match host.trim().split_once("://") {
        Some(("https" | "wss", rest)) => ("wss", rest),
        Some((_, rest)) => ("ws", rest),
        None => ("ws", host.trim()),
    };
    let rest = rest.trim_end_matches('/');
    let authority = rest.split('/').next().filter(|a| !a.is_empty() && !a.contains(['?', '@', '#', ' ']))?;
    let port = if authority.contains(':') { "" } else { ":8080" };
    let path = &rest[authority.len()..];
    let query = token.filter(|t| !t.is_empty()).map(|t| format!("?token={}", encoded(t))).unwrap_or_default();
    Some(format!("{scheme}://{authority}{port}{path}/api{query}"))
}

fn encoded(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

impl Driver for Zigbee2Mqtt {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let token = secret.as_ref().and_then(|s| s["token"].as_str());
        let url = websocket(config["host"].as_str().unwrap_or_default(), token).ok_or_else(|| Error::Invalid("the address of Zigbee2MQTT is required".into()))?;
        Ok(Self { url, connection: RefCell::new(None), network: RefCell::default() })
    }

    /// Its web interface carries its name; ours is published on 8088.
    fn identify(address: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        [8080, 8088].into_iter().find_map(|port| {
            let answer = host::request("GET", &format!("http://{address}:{port}/"), &[], None, 2000).ok()?;
            let page = String::from_utf8_lossy(&answer.body);
            (answer.status == 200 && page.contains("<title>Zigbee2MQTT</title>")).then(|| Found {
                model: "Zigbee2MQTT".into(),
                port: Some(port),
                host: Some(format!("{address}:{port}")),
                ..Found::default()
            })
        })
    }

    fn describe(&self) -> Result<Described> {
        self.connect()?;
        let n = self.network.borrow();
        let bridge = breezone_module_sdk::device(BRIDGE, "zigbee.bridge", &["zigbee.bridge@1", "network.mesh@1"], "Zigbee2MQTT");
        Ok(Described {
            model: "Zigbee2MQTT".into(),
            firmware: n.version.clone(),
            identity: None,
            devices: std::iter::once(bridge).chain(n.devices.iter().map(Device::info)).collect(),
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.connect()?;
        Ok(self.network.borrow().states())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        self.connect()?;
        if reference == BRIDGE && trait_name == "zigbee.bridge" && action == "pair" {
            let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("`on` is required".into()))?;
            return self.publish("bridge/request/permit_join", json!({ "time": if on { PAIRING_S } else { 0 } }));
        }
        if reference == BRIDGE && trait_name == "network.mesh" && action == "scan" {
            self.publish("bridge/request/networkmap", json!({"type": "raw", "routes": false}))?;
            self.network.borrow_mut().scanning = true;
            host::changed();
            return Ok(());
        }
        let (topic, payload) = {
            let n = self.network.borrow();
            let device = n.devices.iter().find(|d| d.reference == reference).ok_or_else(|| Error::Unsupported(format!("{reference}: unknown device")))?;
            let payload = device.command(trait_name, action, params).ok_or_else(|| Error::Unsupported(format!("{reference}: {trait_name}.{action}")))?;
            (format!("{}/set", device.topic), payload)
        };
        self.publish(&topic, payload)
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        match self.connection.borrow_mut().as_mut() {
            Some((current, heard)) if *current == subscription => *heard = host::now(),
            _ => return Ok(()),
        }
        if self.network.borrow_mut().take(data) {
            host::changed();
        }
        Ok(())
    }

    /// The devices as Breezone understood them, with what they last published.
    fn diagnostic(&self) -> Result<Value> {
        self.connect()?;
        let n = self.network.borrow();
        let devices: Vec<Value> =
            n.devices.iter().map(|d| json!({"reference": d.reference, "name": d.name, "traits": d.info().traits, "published": n.published.get(&d.topic)})).collect();
        Ok(json!({ "version": n.version, "devices": devices }))
    }

    fn close(&self) {
        if let Some((subscription, _)) = self.connection.borrow_mut().take() {
            host::unsubscribe(subscription);
        }
    }
}

module!(Zigbee2Mqtt);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;

    const MANIFEST: &str = include_str!("../manifest.json");

    fn message(topic: &str, payload: Value) -> Vec<u8> {
        json!({"topic": topic, "payload": payload}).to_string().into_bytes()
    }

    fn value(name: &str, kind: &str) -> Value {
        json!({"type": kind, "name": name, "property": name, "access": 1})
    }

    fn zigbee(address: &str, name: &str, exposes: Value) -> Value {
        json!({"ieee_address": address, "friendly_name": name, "type": "EndDevice", "definition": {"exposes": exposes}})
    }

    fn network() -> Zigbee2Mqtt {
        testing::reset();
        let switch = json!({"type": "binary", "name": "state", "property": "state", "value_on": "ON", "value_off": "OFF", "access": 7});
        let devices = json!([
            {"ieee_address": "0x00", "friendly_name": "Coordinator", "type": "Coordinator"},
            zigbee("0x01", "porte", json!([value("contact", "binary"), value("battery", "numeric")])),
            zigbee("0x02", "prise", json!([{"type": "switch", "features": [switch]}, value("power", "numeric"), value("energy", "numeric")])),
            zigbee("0x03", "lampe", json!([{"type": "light", "features": [switch,
                {"type": "numeric", "name": "brightness", "property": "brightness", "value_max": 254},
                {"type": "numeric", "name": "color_temp", "property": "color_temp", "value_min": 153, "value_max": 500}]}])),
            zigbee("0x04", "bouton", json!([{"type": "enum", "name": "action", "property": "action", "values": ["single", "double", "hold"]}])),
            zigbee("0x05", "sirene", json!([{"type": "binary", "name": "alarm", "property": "alarm", "value_on": true, "value_off": false, "access": 7}])),
        ]);
        for (topic, payload) in [
            ("bridge/info", json!({"version": "2.1.0", "permit_join": false})),
            ("bridge/devices", devices),
            ("porte", json!({"contact": true, "battery": 80})),
            ("prise", json!({"state": "ON", "power": 36.5, "energy": 12.0})),
            ("lampe", json!({"state": "OFF", "brightness": 127, "color_temp": 250})),
            ("sirene", json!({"alarm": false})),
        ] {
            testing::incoming(1, message(topic, payload));
        }
        testing::open(json!({"host": "192.168.1.40"}), None)
    }

    #[test]
    fn devices_and_their_states() {
        let z = network();
        let described = z.describe().unwrap();
        let found: Vec<(&str, &str)> = described.devices.iter().map(|d| (d.reference.as_str(), d.kind.as_str())).collect();
        assert_eq!(found, vec![("bridge", "zigbee.bridge"), ("0x01", "sensor"), ("0x02", "switch.relay"), ("0x03", "light"), ("0x04", "remote"), ("0x05/alarm", "other")]);
        let s = testing::check(&z, MANIFEST);
        assert_eq!(s["bridge"]["devices"], 5);
        assert_eq!((&s["0x01"]["open"], &s["0x01"]["battery"]), (&json!(false), &json!(80.0)));
        assert_eq!((&s["0x02"]["on"], &s["0x02"]["power"], &s["0x02"]["energy_in"]), (&json!(true), &json!(36.5), &json!(12.0)));
        assert_eq!((&s["0x03"]["brightness"], &s["0x03"]["color_temp"], &s["0x03"]["color_temp_max"]), (&json!(50), &json!(4000), &json!(6540)));
        assert_eq!(s["0x05/alarm"]["on"], false);
    }

    #[test]
    fn commands_pairing_events_and_presses() {
        let z = network();
        z.describe().unwrap();
        let params = |v: Value| v.as_object().unwrap().clone();
        z.act("0x03", "light", "set", &params(json!({"on": true, "brightness": 100}))).unwrap();
        z.act("bridge", "zigbee.bridge", "pair", &params(json!({"on": true}))).unwrap();
        let sent: Vec<Value> = testing::sent().iter().map(|(_, d)| serde_json::from_slice(d).unwrap()).collect();
        assert_eq!(sent[0], json!({"topic": "lampe/set", "payload": {"state": "ON", "brightness": 254}}));
        assert_eq!(sent[1], json!({"topic": "bridge/request/permit_join", "payload": {"time": 60}}));

        z.on_message(1, &message("porte", json!({"contact": false}))).unwrap();
        z.on_message(1, &message("bouton", json!({"action": "hold"}))).unwrap();
        assert_eq!(testing::presses(), vec![("0x04".to_string(), 1, "long".to_string())]);
        assert!(testing::changed_count() > 0);
        assert_eq!(testing::check(&z, MANIFEST)["0x01"]["open"], true);
    }

    #[test]
    fn recognised_on_the_network() {
        testing::reset();
        testing::answer("GET", "http://192.168.1.40:8088/", 200, "<html><title>Zigbee2MQTT</title>");
        testing::answer("GET", "http://192.168.1.41:8080/", 200, "<title>Other</title>");
        let found = Zigbee2Mqtt::identify("192.168.1.40", None).unwrap();
        assert_eq!(found.host.as_deref(), Some("192.168.1.40:8088"));
        assert!(Zigbee2Mqtt::identify("192.168.1.41", None).is_none());
    }

    #[test]
    fn network_map() {
        let z = network();
        z.describe().unwrap();
        z.act("bridge", "network.mesh", "scan", &State::new()).unwrap();
        let link = |a: &str, b: &str, q: u32| json!({"source": {"ieeeAddr": a}, "target": {"ieeeAddr": b}, "linkquality": q});
        let value = json!({"nodes": [{"ieeeAddr": "0x00", "type": "Coordinator", "friendlyName": "Coordinator"}, {"ieeeAddr": "0x02", "type": "Router", "friendlyName": "prise"}],
            "links": [link("0x02", "0x00", 40), link("0x00", "0x02", 180)]});
        z.on_message(1, &message("bridge/response/networkmap", json!({"status": "ok", "data": {"type": "raw", "value": value}}))).unwrap();
        let state = testing::check(&z, MANIFEST)["bridge"].clone();
        assert_eq!(state["scanning"], false);
        assert_eq!(state["links"], json!([{"source": "0x00", "target": "0x02", "strength": "strong", "quality": 180}]));
        assert!(!state["nodes"].to_string().contains("prise"));
    }

    #[test]
    fn addresses_as_typed() {
        assert_eq!(websocket("192.168.1.2", None).as_deref(), Some("ws://192.168.1.2:8080/api"));
        assert_eq!(websocket("http://nas.local:8099/", Some("a b")).as_deref(), Some("ws://nas.local:8099/api?token=a%20b"));
        assert_eq!(websocket(" ", None), None);
    }

    #[test]
    fn a_silent_server_is_unreachable() {
        testing::reset();
        let z: Zigbee2Mqtt = testing::open(json!({"host": "192.168.1.40"}), None);
        assert!(z.read().is_err());
    }
}
