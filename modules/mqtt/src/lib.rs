//! Devices an MQTT broker announces, in the discovery format Home Assistant defined and most
//! firmwares publish (Tasmota, ESPHome, OpenBeken, Zigbee2MQTT, homemade devices…). Breezone is a
//! client of the broker: a TCP connection the host keeps open (`host::subscribe`), MQTT 3.1.1 on
//! it (`packet`), and a beat to keep it alive.

mod discovery;
mod packet;
mod zwave;

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Found, ReadUntil, Result, State, Value};
use discovery::{Device, Discovery, Published};
use packet::{Decoder, Packet};
use std::cell::RefCell;
use std::collections::HashSet;

const PORT: u16 = 1883;
const PREFIX: &str = "homeassistant";
const KEEP_ALIVE_S: u16 = 60;
/// Without anything from the broker this long, the connection is opened again.
const QUIET_S: i64 = 150;
const BEAT_MS: u32 = 30_000;
const FIRST_MS: u32 = 10_000;
/// Once subscribed, how long a silence ends what the broker kept (its retained messages).
const SETTLE_MS: u32 = 700;
/// Topics per SUBSCRIBE.
const CHUNK: usize = 50;

struct Link {
    subscription: u32,
    beat: Option<u32>,
    heard: i64,
    decoder: Decoder,
    next_id: u16,
    subscribed: HashSet<String>,
    /// Subscribed since the connection, nothing heard yet: a broker that keeps its retained
    /// messages a moment late (on disk) misses a value published with its announcement.
    waiting: HashSet<String>,
}

#[derive(Default)]
struct Broker {
    discovery: Discovery,
    devices: Vec<Device>,
    published: Published,
    /// Topics of entities announced since the last subscription.
    unsubscribed: Vec<String>,
    zwave: zwave::Bridge,
}

impl Broker {
    /// Takes in a message; true when something Breezone shows changed.
    fn take(&mut self, prefix: &str, known: bool, topic: &str, payload: &[u8]) -> bool {
        // Also kept as published: its state is the availability of its devices.
        let bridge = self.zwave.take(topic, payload, host::now()).unwrap_or(false);
        if topic.starts_with(prefix) && topic.ends_with("/config") {
            if !self.discovery.take(prefix, topic, payload) {
                return false;
            }
            self.devices = self.discovery.devices(known);
            self.unsubscribed = self.discovery.topics();
            return true;
        }
        // A press is an event, not a value to keep.
        for d in &self.devices {
            if let Some((button, press)) = d.pressed(topic, payload) {
                host::pressed(&d.reference, button, press);
            }
        }
        self.published.insert(topic.to_string(), payload.to_vec()).as_deref() != Some(payload) || bridge
    }

    fn states(&self) -> Vec<(String, State)> {
        let gateway = self.zwave.present().then(|| (zwave::REFERENCE.to_string(), self.zwave.state()));
        let shown = self.devices.iter().filter(|d| !self.zwave.gone(&d.reference));
        gateway.into_iter().chain(shown.filter_map(|d| Some((d.reference.clone(), d.state(&self.published)?)))).collect()
    }

    fn infos(&self) -> Vec<breezone_module_sdk::DeviceInfo> {
        let gateway = self.zwave.present().then(|| self.zwave.info());
        gateway.into_iter().chain(self.devices.iter().map(Device::info)).collect()
    }
}

pub struct Mqtt {
    address: String,
    user: Option<String>,
    password: Option<String>,
    prefix: String,
    /// Also the devices of firmwares Breezone has a module of its own for.
    known: bool,
    link: RefCell<Option<Link>>,
    broker: RefCell<Broker>,
}

/// `host`, `host:port` or `mqtt://host:port`, to `tcp://host:port`.
fn address(typed: &str) -> Result<String> {
    let typed = typed.trim().trim_end_matches('/');
    let rest = match typed.split_once("://") {
        Some(("mqtt" | "tcp", rest)) => rest,
        Some(("mqtts" | "ssl" | "tls", _)) => return Err(Error::Invalid("an encrypted connection (mqtts) is not supported yet: use port 1883 on the local network".into())),
        Some(_) => return Err(Error::Invalid("the address of the broker is host or host:port".into())),
        None => typed,
    };
    if rest.is_empty() || rest.contains(['/', '?', '@', '#', ' ']) {
        return Err(Error::Invalid("the address of the broker is required".into()));
    }
    let port = if rest.rsplit_once(':').is_some_and(|(_, p)| p.parse::<u16>().is_ok()) { String::new() } else { format!(":{PORT}") };
    Ok(format!("tcp://{rest}{port}"))
}

impl Mqtt {
    fn send(&self, data: &[u8]) -> Result<()> {
        let subscription = self.link.borrow().as_ref().map(|l| l.subscription).ok_or_else(|| Error::Unreachable("not connected".into()))?;
        host::send(subscription, data)
    }

    /// Reads what comes during a call until `wait` of silence (the first message waited for
    /// `first`), each packet handled; stops early once `until` is seen.
    fn drain(&self, first: u32, wait: u32, until: impl Fn(&Packet) -> bool) -> Result<bool> {
        let subscription = self.link.borrow().as_ref().map(|l| l.subscription).ok_or_else(|| Error::Unreachable("not connected".into()))?;
        let mut timeout = first;
        // Bounded: a busy broker never falls silent.
        for _ in 0..5000 {
            let Ok(data) = host::receive(subscription, timeout) else { return Ok(false) };
            timeout = wait;
            for p in self.feed(&data)? {
                if until(&p) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// Puts the bytes received together and handles each packet; gives them back.
    fn feed(&self, data: &[u8]) -> Result<Vec<Packet>> {
        let packets = {
            let mut link = self.link.borrow_mut();
            let link = link.as_mut().ok_or_else(|| Error::Unreachable("not connected".into()))?;
            link.heard = host::now();
            let packets = link.decoder.push(data);
            if link.decoder.broken {
                drop(packets);
                return Err(Error::Unreachable("the broker sent something that is not MQTT".into()));
            }
            packets
        };
        let mut changed = false;
        for p in &packets {
            if let Packet::Publish { topic, payload, id } = p {
                if let Some(id) = id {
                    self.send(&packet::puback(*id))?;
                }
                if let Some(l) = self.link.borrow_mut().as_mut() {
                    l.waiting.remove(topic.as_str());
                }
                changed |= self.broker.borrow_mut().take(&self.prefix, self.known, topic, payload);
            }
        }
        if changed {
            host::changed();
        }
        Ok(packets)
    }

    /// Subscribes to the topics of the entities not subscribed yet.
    fn subscribe_new(&self) -> Result<bool> {
        let topics = std::mem::take(&mut self.broker.borrow_mut().unsubscribed);
        let fresh: Vec<String> = {
            let link = self.link.borrow();
            let Some(link) = link.as_ref() else { return Ok(false) };
            topics.into_iter().filter(|t| !link.subscribed.contains(t)).collect()
        };
        for chunk in fresh.chunks(CHUNK) {
            let id = {
                let mut link = self.link.borrow_mut();
                let link = link.as_mut().ok_or_else(|| Error::Unreachable("not connected".into()))?;
                link.next_id = link.next_id.wrapping_add(1).max(1);
                link.subscribed.extend(chunk.iter().cloned());
                link.waiting.extend(chunk.iter().cloned());
                link.next_id
            };
            self.send(&packet::subscribe(id, chunk))?;
        }
        Ok(!fresh.is_empty())
    }

    /// Subscribes once more to what said nothing since: the broker sends its retained message now.
    fn ask_again(&self) -> Result<()> {
        let mut topics: Vec<String> = match self.link.borrow_mut().as_mut() {
            Some(link) => link.waiting.drain().collect(),
            None => return Ok(()),
        };
        topics.sort();
        for chunk in topics.chunks(CHUNK) {
            let id = {
                let mut link = self.link.borrow_mut();
                let link = link.as_mut().ok_or_else(|| Error::Unreachable("not connected".into()))?;
                link.next_id = link.next_id.wrapping_add(1).max(1);
                link.next_id
            };
            self.send(&packet::subscribe(id, chunk))?;
        }
        Ok(())
    }

    fn connect(&self) -> Result<()> {
        if self.link.borrow().as_ref().is_some_and(|l| host::now() - l.heard < QUIET_S) {
            return Ok(());
        }
        self.close();
        let subscription = host::subscribe(&self.address)?;
        let client = format!("breezone-{:x}", host::now().wrapping_mul(31).wrapping_add(i64::from(subscription)));
        *self.link.borrow_mut() =
            Some(Link { subscription, beat: None, heard: host::now(), decoder: Decoder::default(), next_id: 1, subscribed: HashSet::new(), waiting: HashSet::new() });
        *self.broker.borrow_mut() = Broker::default();
        let opened = (|| -> Result<()> {
            self.send(&packet::connect(&client, self.user.as_deref(), self.password.as_deref(), KEEP_ALIVE_S))?;
            let refused = std::cell::Cell::new(None);
            let accepted = self.drain(FIRST_MS, FIRST_MS, |p| match p {
                Packet::ConnAck(code) => {
                    refused.set((*code != 0).then_some(*code));
                    true
                }
                _ => false,
            })?;
            match (accepted, refused.get()) {
                (false, _) => return Err(Error::Unreachable("the broker did not answer (address, port?)".into())),
                (true, Some(4 | 5)) => return Err(Error::Invalid("the broker refused the user or the password".into())),
                (true, Some(code)) => return Err(Error::Unreachable(format!("the broker refused the connection ({code})"))),
                (true, None) => {}
            }
            let mut first = vec![format!("{}/#", self.prefix)];
            first.extend(zwave::topics());
            if let Some(l) = self.link.borrow_mut().as_mut() {
                l.subscribed.extend(first.iter().cloned());
            }
            self.send(&packet::subscribe(1, &first))?;
            self.drain(FIRST_MS, SETTLE_MS, |_| false)?;
            // Devices announce themselves again when they see this.
            self.send(&packet::publish(&format!("{}/status", self.prefix), b"online", false))?;
            if self.subscribe_new()? {
                self.drain(FIRST_MS, SETTLE_MS, |_| false)?;
            }
            Ok(())
        })();
        if let Err(e) = opened {
            self.close();
            return Err(e);
        }
        let beat = host::ticks(BEAT_MS).ok();
        if let Some(link) = self.link.borrow_mut().as_mut() {
            link.beat = beat;
        }
        Ok(())
    }

    fn publish(&self, topic: &str, payload: &str, retain: bool) -> Result<()> {
        let data = packet::publish(topic, payload.as_bytes(), retain);
        self.connect()?;
        if self.send(&data).is_ok() {
            return Ok(());
        }
        self.close();
        self.connect()?;
        self.send(&data)
    }
}

impl Driver for Mqtt {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let text = |v: &Value, k: &str| v[k].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let prefix = text(&config, "prefix").unwrap_or_else(|| PREFIX.to_string());
        if prefix.contains(['#', '+']) {
            return Err(Error::Invalid("the discovery prefix cannot hold # or +".into()));
        }
        Ok(Self {
            address: address(config["host"].as_str().unwrap_or_default())?,
            user: text(&config, "user"),
            password: secret.as_ref().and_then(|s| text(s, "password")),
            prefix: prefix.trim_end_matches('/').to_string(),
            known: config["keep_known"].as_bool().unwrap_or(false),
            link: RefCell::new(None),
            broker: RefCell::default(),
        })
    }

    /// A broker answers a CONNECT with a CONNACK.
    fn identify(address: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        let answer = host::exchange(&format!("tcp://{address}:{PORT}"), &packet::connect("breezone-scan", None, None, 10), ReadUntil::Bytes(4), 2000).ok()?;
        (answer.first() == Some(&0x20) && answer.get(1) == Some(&2)).then(|| Found { model: "MQTT".into(), ..Found::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.connect()?;
        let b = self.broker.borrow();
        Ok(Described { model: "MQTT".into(), firmware: None, identity: None, devices: b.infos() })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.connect()?;
        Ok(self.broker.borrow().states())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        self.connect()?;
        if reference == zwave::REFERENCE && trait_name == "network.mesh" && self.broker.borrow().zwave.present() {
            let (topic, payload) = self.broker.borrow_mut().zwave.request(action, params)?;
            self.publish(&topic, &payload, false)?;
            host::changed();
            return Ok(());
        }
        let commands = {
            let b = self.broker.borrow();
            let device = b.devices.iter().find(|d| d.reference == reference).ok_or_else(|| Error::Unsupported(format!("{reference}: unknown device")))?;
            device.command(trait_name, action, params).ok_or_else(|| Error::Unsupported(format!("{reference}: {trait_name}.{action}")))?
        };
        for (topic, payload, retain) in commands {
            self.publish(&topic, &payload, retain)?;
        }
        Ok(())
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        let (current, beat) = match self.link.borrow().as_ref() {
            Some(l) => (l.subscription, l.beat),
            None => return Ok(()),
        };
        if Some(subscription) == beat {
            let quiet = self.link.borrow().as_ref().is_some_and(|l| host::now() - l.heard >= QUIET_S);
            if quiet {
                self.close();
                return Ok(());
            }
            if self.send(&packet::pingreq()).is_err() || self.ask_again().is_err() {
                self.close();
            }
            return Ok(());
        }
        if subscription != current {
            return Ok(());
        }
        if self.feed(data).is_err() {
            self.close();
            return Ok(());
        }
        self.subscribe_new().map(|_| ())
    }

    /// The entities as Breezone understood them, with what they last published.
    fn diagnostic(&self) -> Result<Value> {
        self.connect()?;
        let b = self.broker.borrow();
        let devices: Vec<Value> = b.devices.iter().map(|d| json!({"reference": d.reference, "name": d.name, "traits": d.info().traits})).collect();
        let ignored: Vec<Value> = b
            .discovery
            .entities
            .iter()
            .filter(|(_, e)| discovery::IGNORED.contains(&e.component.as_str()) || (!self.known && e.by_known_firmware()))
            .map(|(topic, e)| json!({"topic": topic, "component": e.component, "known_firmware": e.by_known_firmware()}))
            .collect();
        Ok(json!({"entities": b.discovery.entities.len(), "devices": devices, "ignored": ignored, "topics": b.published.len()}))
    }

    fn close(&self) {
        if let Some(link) = self.link.borrow_mut().take() {
            let _ = host::send(link.subscription, &packet::disconnect());
            host::unsubscribe(link.subscription);
            if let Some(beat) = link.beat {
                host::unsubscribe(beat);
            }
        }
    }
}

module!(Mqtt);

#[cfg(test)]
mod tests;
