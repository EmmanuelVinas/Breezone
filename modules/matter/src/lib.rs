//! Matter devices through a Matter server, the way Home Assistant does it: the server is the
//! Matter controller (pairing, keys, network), Breezone listens to its WebSocket
//! (`ws://host:5580/ws`) and sends it commands.

mod nodes;

use breezone_module_sdk::{host, json, module, serde_json, Described, Driver, Error, Found, Result, State, Value};
use nodes::Device;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

const GATEWAY: &str = "server";
const LISTEN: &str = "listen";
const TOPOLOGY: &str = "topology";
const ADD: &str = "add";
/// Without any message this long, the connection is opened again (it may be dead).
const QUIET_S: i64 = 900;
const ANSWER_MS: u32 = 10_000;

#[derive(Default)]
struct Network {
    nodes: BTreeMap<u64, Value>,
    version: Option<String>,
    listed: bool,
    topology: Value,
    scanning: bool,
    scanned_at: Option<i64>,
    adding: Option<&'static str>,
    add_error: Option<String>,
}

impl Network {
    fn add(&mut self, node: Value) {
        if let Some(id) = node["node_id"].as_u64() {
            self.nodes.insert(id, node);
        }
    }

    /// Takes one message in; true when something changed. Presses are told as they come.
    fn take(&mut self, data: &[u8]) -> bool {
        let Ok(mut message) = serde_json::from_slice::<Value>(data) else { return false };
        if let Some(version) = message["sdk_version"].as_str() {
            self.version = Some(version.to_string());
            return false;
        }
        if message["message_id"] == LISTEN {
            if let Value::Array(list) = message["result"].take() {
                self.nodes.clear();
                list.into_iter().for_each(|n| self.add(n));
                self.listed = true;
            }
            return self.listed;
        }
        if message["message_id"] == TOPOLOGY {
            self.scanning = false;
            if message["result"].is_object() {
                self.topology = message["result"].take();
                self.scanned_at = Some(host::now());
            }
            return true;
        }
        if message["message_id"] == ADD {
            let failed = !message["error_code"].is_null();
            self.adding = Some(if failed { "failed" } else { "no" });
            self.add_error = message["details"].as_str().filter(|_| failed).map(str::to_string);
            return true;
        }
        let event = message["event"].as_str().unwrap_or_default().to_string();
        let data = message["data"].take();
        match event.as_str() {
            "node_added" | "node_updated" => {
                self.add(data);
                true
            }
            "node_removed" => data.as_u64().is_some_and(|id| self.nodes.remove(&id).is_some()),
            "attribute_updated" => {
                let (Some(id), Some(path)) = (data[0].as_u64(), data[1].as_str()) else { return false };
                let Some(attributes) = self.nodes.get_mut(&id).and_then(|n| n["attributes"].as_object_mut()) else { return false };
                attributes.insert(path.to_string(), data[2].clone()).as_ref() != Some(&data[2])
            }
            "node_event" => {
                self.pressed(&data);
                false
            }
            _ => false,
        }
    }

    fn pressed(&self, event: &Value) {
        if event["cluster_id"] != nodes::SWITCH {
            return;
        }
        let (Some(id), Some(endpoint)) = (event["node_id"].as_u64(), event["endpoint_id"].as_u64()) else { return };
        let endpoint = endpoint as u32;
        let Some(node) = self.nodes.get(&id) else { return };
        let press = match event["event_id"].as_u64() {
            // Long press.
            Some(2) => "long",
            // Release of a switch that does not count presses.
            Some(3) if !nodes::counts_presses(node, endpoint) => "single",
            // Count of presses done.
            Some(6) => match event["data"]["totalNumberOfPressesCounted"].as_u64() {
                Some(1) => "single",
                Some(2) => "double",
                _ => return,
            },
            _ => return,
        };
        let group = nodes::buttons(node, endpoint);
        if let Some(position) = group.iter().position(|e| *e == endpoint) {
            host::pressed(&format!("{id}/{}", group[0]), position as u32 + 1, press);
        }
    }

    fn devices(&self) -> Vec<Device> {
        self.nodes.values().flat_map(nodes::devices_of).collect()
    }

    /// The map the server drew, without any name: Breezone shows those the user may see.
    fn mesh(&self) -> (Vec<Value>, Vec<Value>) {
        let list = |key: &str| self.topology[key].as_array().map(Vec::as_slice).unwrap_or_default();
        let nodes = list("nodes")
            .iter()
            .map(|n| {
                let relays = matches!(n["kind"].as_str(), Some("border_router" | "wifi_ap"));
                json!({"id": n["id"], "ref": n["node_id"].as_u64().map(|i| i.to_string()), "role": if relays { "hub" } else { "end" },
                    "network": n["network_type"], "online": n["available"] != false})
            })
            .collect();
        let links = list("connections").iter().map(|c| json!({"source": c["source"], "target": c["target"], "strength": c["strength"]})).collect();
        (nodes, links)
    }

    fn gateway(&self) -> State {
        let unavailable = self.nodes.values().filter(|n| n["available"] == false).count();
        let (nodes, links) = self.mesh();
        let mut state = json!({"online": true, "devices": self.nodes.len(), "unavailable": unavailable,
            "nodes": nodes, "links": links, "scanning": self.scanning, "adding": self.adding.unwrap_or("no")});
        if let Some(at) = self.scanned_at {
            state["scanned_at"] = json!(at);
        }
        if let Some(error) = &self.add_error {
            state["add_error"] = json!(error);
        }
        state.as_object().cloned().unwrap_or_default()
    }
}

pub struct Matter {
    url: String,
    /// The subscription and when it last said something.
    connection: RefCell<Option<(u32, i64)>>,
    network: RefCell<Network>,
    sent: Cell<u64>,
}

impl Matter {
    fn connect(&self) -> Result<u32> {
        if let Some((subscription, heard)) = *self.connection.borrow() {
            if host::now() - heard < QUIET_S {
                return Ok(subscription);
            }
        }
        self.close();
        let subscription = host::subscribe(&self.url)?;
        let mut network = Network::default();
        let listen = json!({"message_id": LISTEN, "command": "start_listening"}).to_string();
        if host::send(subscription, listen.as_bytes()).is_ok() {
            // Bounded: events may come before the answer.
            for _ in 0..1000 {
                let Ok(data) = host::receive(subscription, ANSWER_MS) else { break };
                network.take(&data);
                if network.listed {
                    break;
                }
            }
        }
        if !network.listed {
            host::unsubscribe(subscription);
            return Err(Error::Unreachable("the Matter server did not give its devices (address?)".into()));
        }
        *self.network.borrow_mut() = network;
        *self.connection.borrow_mut() = Some((subscription, host::now()));
        Ok(subscription)
    }

    fn send(&self, node: u64, endpoint: u32, command: nodes::Command) -> Result<()> {
        self.sent.set(self.sent.get() + 1);
        let (command, args) = match command {
            nodes::Command::Invoke(cluster, name, payload) => {
                ("device_command", json!({"node_id": node, "endpoint_id": endpoint, "cluster_id": cluster, "command_name": name, "payload": payload}))
            }
            nodes::Command::Write(cluster, attribute, value) => {
                ("write_attribute", json!({"node_id": node, "attribute_path": format!("{endpoint}/{cluster}/{attribute}"), "value": value}))
            }
            nodes::Command::Timed(cluster, name, payload) => (
                "device_command",
                json!({"node_id": node, "endpoint_id": endpoint, "cluster_id": cluster, "command_name": name, "payload": payload, "timed_request_timeout_ms": 10_000}),
            ),
        };
        self.request(&self.sent.get().to_string(), command, args)
    }

    fn request(&self, id: &str, command: &str, args: Value) -> Result<()> {
        let message = json!({"message_id": id, "command": command, "args": args}).to_string();
        let subscription = self.connect()?;
        if host::send(subscription, message.as_bytes()).is_ok() {
            return Ok(());
        }
        self.close();
        host::send(self.connect()?, message.as_bytes())
    }
}

/// The digits of a manual code, or the text of a QR code.
fn pairing_code(typed: &str) -> Option<String> {
    let typed = typed.trim();
    if typed.starts_with("MT:") {
        return Some(typed.to_string());
    }
    let digits: String = typed.chars().filter(|c| !matches!(c, '-' | ' ')).collect();
    (matches!(digits.len(), 11 | 21) && digits.bytes().all(|b| b.is_ascii_digit())).then_some(digits)
}

impl Matter {
    fn network_action(&self, action: &str, params: &State) -> Result<()> {
        let text = |key: &str| params.get(key).and_then(Value::as_str).ok_or_else(|| Error::Invalid(format!("`{key}` is required")));
        match action {
            "scan" => {
                self.request(TOPOLOGY, "get_network_topology", json!({}))?;
                self.network.borrow_mut().scanning = true;
            }
            "add" => {
                let code = pairing_code(text("code")?).ok_or_else(|| Error::Invalid("this is not a Matter pairing code".into()))?;
                self.request(ADD, "commission_with_code", json!({"code": code, "network_only": true}))?;
                let mut n = self.network.borrow_mut();
                n.adding = Some("running");
                n.add_error = None;
            }
            "ping" | "remove" => {
                let node: u64 = text("node")?.parse().ok().filter(|id| self.network.borrow().nodes.contains_key(id)).ok_or_else(|| Error::Invalid("unknown node".into()))?;
                self.request(action, if action == "ping" { "ping_node" } else { "remove_node" }, json!({"node_id": node}))?;
            }
            _ => return Err(Error::Unsupported(format!("network.mesh.{action}"))),
        }
        host::changed();
        Ok(())
    }
}

/// `host`, `host:port` or an address, to the address of the WebSocket.
fn websocket(host: &str) -> Option<String> {
    let (scheme, rest) = match host.trim().split_once("://") {
        Some(("https" | "wss", rest)) => ("wss", rest),
        Some((_, rest)) => ("ws", rest),
        None => ("ws", host.trim()),
    };
    let authority = rest.split('/').next().filter(|a| !a.is_empty() && !a.contains(['?', '@', '#', ' ']))?;
    let port = if authority.contains(':') { "" } else { ":5580" };
    Some(format!("{scheme}://{authority}{port}/ws"))
}

impl Driver for Matter {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let url = websocket(config["host"].as_str().unwrap_or_default()).ok_or_else(|| Error::Invalid("the address of the Matter server is required".into()))?;
        Ok(Self { url, connection: RefCell::new(None), network: RefCell::default(), sent: Cell::new(0) })
    }

    /// A Matter server tells its version and how many nodes it has at `/health`.
    fn identify(address: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        let (status, health) = host::get_json(&format!("http://{address}:5580/health"), 2000).ok()?;
        let version = health["version"].as_str()?;
        health["node_count"].as_u64()?;
        (status == 200).then(|| Found { model: "Matter Server".into(), firmware: Some(version.into()), ..Found::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.connect()?;
        let n = self.network.borrow();
        let gateway = breezone_module_sdk::device(GATEWAY, "other", &["gateway@1", "network.mesh@1"], "Matter");
        Ok(Described {
            model: "Matter".into(),
            firmware: n.version.clone(),
            identity: None,
            devices: std::iter::once(gateway).chain(n.devices().iter().map(Device::info)).collect(),
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.connect()?;
        let n = self.network.borrow();
        // An unreachable node keeps no state: what it last said may be old.
        let reachable = |d: &Device| n.nodes.get(&d.node).is_some_and(|node| node["available"] != false);
        Ok(std::iter::once((GATEWAY.to_string(), n.gateway())).chain(n.devices().into_iter().filter(reachable).map(|d| (d.reference, d.state))).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        self.connect()?;
        if reference == GATEWAY && trait_name == "network.mesh" {
            return self.network_action(action, params);
        }
        let (node, endpoint, commands) = {
            let n = self.network.borrow();
            let device = n.devices().into_iter().find(|d| d.reference == reference).ok_or_else(|| Error::Unsupported(format!("{reference}: unknown device")))?;
            let commands =
                nodes::commands(&n.nodes[&device.node], &device, trait_name, action, params).ok_or_else(|| Error::Unsupported(format!("{reference}: {trait_name}.{action}")))?;
            (device.node, device.endpoint, commands)
        };
        commands.into_iter().try_for_each(|c| self.send(node, endpoint, c))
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

    /// The devices as Breezone understood them. Not the raw attributes: they hold network details.
    fn diagnostic(&self) -> Result<Value> {
        self.connect()?;
        let n = self.network.borrow();
        let devices: Vec<Value> = n.devices().iter().map(|d| json!({"reference": d.reference, "name": d.name, "traits": d.traits, "state": d.state})).collect();
        Ok(json!({ "version": n.version, "devices": devices }))
    }

    fn close(&self) {
        if let Some((subscription, _)) = self.connection.borrow_mut().take() {
            host::unsubscribe(subscription);
        }
    }
}

module!(Matter);

#[cfg(test)]
mod tests;
