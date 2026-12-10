//! Tuya, Smart Life and the many brands sold with their app. Through Tuya's cloud: the project
//! of Tuya's developer platform to which the app's account is linked (as Gladys Assistant does).
//! One request lists the devices with their status and local keys; each device's specification
//! gives the ranges and scales of its codes and the numbers of their data points, kept in the
//! store. And directly on the local network for each device heard announcing itself there (as
//! Home Assistant's tuya-local does): read and driven without the cloud, faster, and still when the
//! Internet is down; the cloud answers for the others.

mod cloud;
mod crypto;
mod local;
mod map;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{host, module, serde_json, Described, Driver, Error, Result, State, Value};
use cloud::Cloud;
use local::Version;
use map::{Part, Spec, Status};
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

struct Known {
    id: String,
    name: String,
    category: String,
    product: String,
    spec: Spec,
    parts: Vec<Part>,
    left: Vec<String>,
    /// The key the device ciphers its local exchanges with (16 characters).
    local_key: Option<[u8; 16]>,
}

/// A connection kept with a device of the local network (TCP 6668).
struct Link {
    subscription: u32,
    version: Version,
    /// The local key (3.3), or the session key worked out from it (3.4, 3.5).
    key: [u8; 16],
    seq: u32,
    buf: Vec<u8>,
    /// A device of 3.3 that wants its data points listed in the question.
    device22: bool,
}

/// While every device answers on the local network, the cloud's list is asked this often only.
const CLOUD_EVERY_S: i64 = 600;
/// A device that did not answer on the local network is tried again after this.
const RETRY_S: i64 = 60;
/// What keeps the connections open: a device closes a silent one after about 30 s.
const HEART_BEAT_MS: u32 = 10_000;
const ANSWER_MS: u32 = 3_000;

pub struct Tuya {
    cloud: Cloud,
    uid: String,
    known: RefCell<Vec<Known>>,
    status: RefCell<BTreeMap<String, Status>>,
    /// The last list of the cloud, and when it came.
    list: RefCell<Option<(i64, Vec<Value>)>>,
    /// The subscriptions to the ports of the announces, once opened.
    listening: RefCell<Option<Vec<u32>>>,
    /// The devices of this account heard on the local network: (address, version).
    heard: RefCell<BTreeMap<String, (String, String)>>,
    links: RefCell<BTreeMap<String, Link>>,
    beat: Cell<Option<u32>>,
    /// When a device last failed on the local network.
    failed: RefCell<BTreeMap<String, i64>>,
    /// The devices read on the local network at the last reading.
    local: RefCell<BTreeSet<String>>,
}

fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    if getrandom::fill(&mut b).is_err() {
        // Never in Breezone; a nonce made of the time is still one.
        let t = host::now().to_be_bytes();
        for (i, x) in b.iter_mut().enumerate() {
            *x = t[i % 8] ^ (i as u8);
        }
    }
    b
}

impl Tuya {
    fn list(&self) -> Result<Vec<Value>> {
        let v = self.cloud.request("GET", &format!("/v1.0/users/{}/devices", self.uid), None)?;
        let list = match v {
            Value::Array(a) => a,
            v => v["list"].as_array().or_else(|| v["devices"].as_array()).cloned().unwrap_or_default(),
        };
        Ok(list.into_iter().filter(|d| d["id"].is_string()).collect())
    }

    /// The cloud's list: kept for a while when every device answers on the local network, and the
    /// last one when the cloud does not answer (with whether it is the cloud's of now).
    fn devices(&self) -> Result<(Vec<Value>, bool)> {
        let now = host::now();
        let kept = self.list.borrow().clone();
        if let Some((at, list)) = &kept {
            let all_local = { !self.known.borrow().is_empty() && self.known.borrow().iter().all(|k| self.local.borrow().contains(&k.id)) };
            if all_local && now - at < CLOUD_EVERY_S {
                return Ok((list.clone(), false));
            }
        }
        match self.list() {
            Ok(list) => {
                self.list.replace(Some((now, list.clone())));
                Ok((list, true))
            }
            Err(e) => match kept {
                Some((_, list)) if !self.heard.borrow().is_empty() => {
                    host::log("warn", &format!("the cloud does not answer ({e:?}): the local network only"));
                    Ok((list, false))
                }
                _ => Err(e),
            },
        }
    }

    fn spec(&self, id: &str) -> Spec {
        let key = format!("specs:{id}");
        if let Some(kept) = host::store_get(&key).and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
            return Spec::of(&kept);
        }
        // Version 1.1 gives the numbers of the data points; 1.0 is kept for a project without it.
        let asked = self.cloud.request("GET", &format!("/v1.1/devices/{id}/specifications"), None).map(|v| (v, true));
        match asked.or_else(|_| self.cloud.request("GET", &format!("/v1.0/devices/{id}/specifications"), None).map(|v| (v, false))) {
            Ok((v, numbered)) => {
                let kept = json!({"status": v["status"], "functions": v["functions"]});
                if numbered {
                    host::store_set(&key, Some(kept.to_string().as_bytes()));
                }
                Spec::of(&kept)
            }
            Err(e) => {
                host::log("warn", &format!("{id}: no specification ({e:?})"));
                Spec::default()
            }
        }
    }

    /// Learns the devices of the list it does not know yet, and keeps their status.
    fn learn(&self, list: &[Value]) {
        let mut known = self.known.borrow_mut();
        let mut status = self.status.borrow_mut();
        for d in list {
            let id = d["id"].as_str().unwrap_or_default().to_string();
            let s = map::status(&d["status"]);
            if !known.iter().any(|k| k.id == id) {
                let spec = self.spec(&id);
                let name = d["name"].as_str().filter(|n| !n.trim().is_empty()).or(d["product_name"].as_str()).unwrap_or("Tuya").trim().to_string();
                let category = d["category"].as_str().unwrap_or_default().to_string();
                let (parts, left) = map::parts(&id, &name, &category, &spec, &s);
                let local_key = d["local_key"].as_str().and_then(|k| k.as_bytes().try_into().ok());
                // Where it was last heard, so that it is reached before its next announce.
                if let Some((ip, version)) =
                    host::store_get(&format!("lan:{id}")).and_then(|b| String::from_utf8(b).ok()).and_then(|t| t.split_once(' ').map(|(a, b)| (a.to_string(), b.to_string())))
                {
                    self.heard.borrow_mut().entry(id.clone()).or_insert((ip, version));
                }
                known.push(Known { id: id.clone(), name, category, product: d["product_name"].as_str().unwrap_or_default().to_string(), spec, parts, left, local_key });
            } else if let Some(k) = known.iter_mut().find(|k| k.id == id) {
                // A key renewed (the device paired again).
                if let Some(key) = d["local_key"].as_str().and_then(|k| k.as_bytes().try_into().ok()) {
                    k.local_key = Some(key);
                }
            }
            status.insert(id, s);
        }
        known.retain(|k| list.iter().any(|d| d["id"].as_str() == Some(&k.id)));
    }

    /// Listens to the announces of the devices, once.
    fn listen(&self) {
        if self.listening.borrow().is_some() {
            return;
        }
        let mut subs = vec![];
        for port in local::ANNOUNCE_PORTS {
            match host::listen_udp(port) {
                Ok(s) => subs.push(s),
                Err(e) => host::log("info", &format!("announces of port {port} not heard ({e:?}): the cloud answers")),
            }
        }
        self.listening.replace(Some(subs));
    }

    fn heard_announce(&self, datagram: &[u8]) {
        let Some(a) = local::announce(datagram) else { return };
        // Only the devices of this account: another's are none of its business.
        if !self.known.borrow().iter().any(|k| k.id == a.id) {
            return;
        }
        let place = (a.ip.clone(), a.version.clone());
        if self.heard.borrow().get(&a.id) != Some(&place) {
            host::store_set(&format!("lan:{}", a.id), Some(format!("{} {}", a.ip, a.version).as_bytes()));
            self.heard.borrow_mut().insert(a.id.clone(), place);
            // Moved: the connection to the former address is dropped.
            self.drop_link(&a.id);
            self.failed.borrow_mut().remove(&a.id);
        }
    }

    fn drop_link(&self, id: &str) {
        if let Some(link) = self.links.borrow_mut().remove(id) {
            host::unsubscribe(link.subscription);
        }
    }

    fn send(link: &mut Link, cmd: u32, payload: &[u8]) -> Result<()> {
        let frame = local::pack(link.version, &link.key, link.seq, cmd, payload, None, random());
        link.seq = link.seq.wrapping_add(1);
        host::send(link.subscription, &frame)
    }

    /// The next frame the device sends, deciphered with `key`.
    fn next(link: &mut Link, key: &[u8; 16]) -> Result<local::Frame> {
        for _ in 0..16 {
            while let Some(raw) = local::next_frame(&mut link.buf) {
                if let Some(f) = local::open(link.version, key, &raw) {
                    return Ok(f);
                }
            }
            let piece = host::receive(link.subscription, ANSWER_MS)?;
            link.buf.extend(piece);
        }
        Err(Error::Invalid("nothing the device says can be read".into()))
    }

    /// Opens a connection to a device heard, with a session key when its version wants one.
    fn connect(&self, id: &str) -> Result<Link> {
        let (ip, version) = self.heard.borrow().get(id).cloned().ok_or_else(|| Error::Unreachable(format!("{id}: not heard on the local network")))?;
        let version = Version::parse(&version).ok_or_else(|| Error::Unsupported(format!("{id}: local protocol {version}")))?;
        let local_key = self.known.borrow().iter().find(|k| k.id == id).and_then(|k| k.local_key).ok_or_else(|| Error::Unsupported(format!("{id}: no local key")))?;
        let subscription = host::subscribe(&format!("tcp://{ip}:{}", local::TCP_PORT))?;
        let mut link = Link { subscription, version, key: local_key, seq: 1, buf: vec![], device22: false };
        if version.negotiates() {
            let nonce: [u8; 16] = random();
            let done = (|| {
                host::send(subscription, &local::negotiation_start(version, &local_key, link.seq, &nonce, random()))?;
                link.seq += 1;
                let answer = loop {
                    let f = Self::next(&mut link, &local_key)?;
                    if f.cmd == local::NEG_RESPONSE {
                        break f;
                    }
                };
                let (finish, session) = local::negotiation_finish(version, &local_key, link.seq, &nonce, &answer.payload, random())
                    .ok_or_else(|| Error::Invalid(format!("{id}: the device refuses its local key")))?;
                host::send(subscription, &finish)?;
                link.seq += 1;
                link.key = session;
                Ok(())
            })();
            if let Err(e) = done {
                host::unsubscribe(subscription);
                return Err(e);
            }
        }
        if self.beat.get().is_none() {
            self.beat.set(host::ticks(HEART_BEAT_MS).ok());
        }
        Ok(link)
    }

    /// The connection to a device: kept, or opened now (not again within a minute of a failure).
    fn link(&self, id: &str) -> Option<Link> {
        if let Some(link) = self.links.borrow_mut().remove(id) {
            return Some(link);
        }
        if !self.heard.borrow().contains_key(id) || self.failed.borrow().get(id).is_some_and(|at| host::now() - at < RETRY_S) {
            return None;
        }
        match self.connect(id) {
            Ok(link) => Some(link),
            Err(e) => {
                host::log("info", &format!("{id}: not reached on the local network ({e:?}): through the cloud"));
                self.failed.borrow_mut().insert(id.to_string(), host::now());
                None
            }
        }
    }

    fn keep(&self, id: &str, link: Link) {
        self.links.borrow_mut().insert(id.to_string(), link);
    }

    fn failed_now(&self, id: &str, link: Link, e: &Error) {
        host::log("info", &format!("{id}: the local connection fails ({e:?})"));
        host::unsubscribe(link.subscription);
        self.failed.borrow_mut().insert(id.to_string(), host::now());
    }

    /// The data points of a device as codes of the cloud (its colour as the cloud gives it).
    fn codes(spec: &Spec, dps: &serde_json::Map<String, Value>) -> Status {
        dps.iter()
            .filter_map(|(dp, v)| {
                let code = spec.dps.get(dp)?;
                let v = match v {
                    Value::String(hex) if code.starts_with("colour_data") => local::colour_from_hex(hex).unwrap_or_else(|| v.clone()),
                    _ => v.clone(),
                };
                Some((code.clone(), v))
            })
            .collect()
    }

    /// The other way, `None` when a code has no data point known.
    fn data_points(spec: &Spec, commands: &[(String, Value)]) -> Option<serde_json::Map<String, Value>> {
        commands
            .iter()
            .map(|(code, v)| {
                let dp = spec.dp(code)?.to_string();
                let v = if code.starts_with("colour_data") { Value::String(local::colour_to_hex(v, code == "colour_data_v2")?) } else { v.clone() };
                Some((dp, v))
            })
            .collect()
    }

    /// The status of a device read on the local network.
    fn read_local(&self, id: &str) -> Option<Status> {
        let spec_dps: Vec<String> = self.known.borrow().iter().find(|k| k.id == id).map(|k| k.spec.dps.keys().cloned().collect())?;
        if spec_dps.is_empty() {
            return None;
        }
        let mut link = self.link(id)?;
        let asked = (|| {
            // What the device pushes meanwhile counts too; its answer, newer, last.
            let mut pushed = serde_json::Map::new();
            for _ in 0..2 {
                let (cmd, payload) = local::query(link.version, id, host::now(), link.device22.then_some(spec_dps.as_slice()));
                Self::send(&mut link, cmd, &payload)?;
                let key = link.key;
                for _ in 0..6 {
                    let f = match Self::next(&mut link, &key) {
                        Ok(f) => f,
                        Err(_) if !pushed.is_empty() => return Ok(pushed),
                        Err(e) => return Err(e),
                    };
                    match local::dps(&f.payload) {
                        Ok(Some(dps)) if f.cmd == cmd => {
                            pushed.extend(dps);
                            return Ok(pushed);
                        }
                        Ok(Some(dps)) => pushed.extend(dps),
                        Ok(None) => {}
                        Err(()) => {
                            link.device22 = true;
                            break;
                        }
                    }
                }
            }
            if pushed.is_empty() {
                Err(Error::Invalid("no data points in the answer".into()))
            } else {
                Ok(pushed)
            }
        })();
        match asked {
            Ok(dps) => {
                self.keep(id, link);
                let known = self.known.borrow();
                let k = known.iter().find(|k| k.id == id)?;
                Some(Self::codes(&k.spec, &dps))
            }
            Err(e) => {
                self.failed_now(id, link, &e);
                None
            }
        }
    }

    /// An order sent on the local network: false when it must go through the cloud.
    fn act_local(&self, id: &str, commands: &[(String, Value)]) -> bool {
        let Some(dps) = self.known.borrow().iter().find(|k| k.id == id).and_then(|k| Self::data_points(&k.spec, commands)) else { return false };
        let Some(mut link) = self.link(id) else { return false };
        let (cmd, payload) = local::control(link.version, id, host::now(), &dps);
        match Self::send(&mut link, cmd, &payload) {
            Ok(()) => {
                self.keep(id, link);
                true
            }
            Err(e) => {
                self.failed_now(id, link, &e);
                false
            }
        }
    }

    /// What a device says on its connection between two calls (a change made on it): its status.
    fn heard_link(&self, subscription: u32, data: &[u8]) {
        let Some(id) = self.links.borrow().iter().find(|(_, l)| l.subscription == subscription).map(|(id, _)| id.clone()) else { return };
        let mut changed = false;
        {
            let mut links = self.links.borrow_mut();
            let Some(link) = links.get_mut(&id) else { return };
            link.buf.extend_from_slice(data);
            let known = self.known.borrow();
            let Some(k) = known.iter().find(|k| k.id == id) else { return };
            while let Some(raw) = local::next_frame(&mut link.buf) {
                let Some(dps) = local::open(link.version, &link.key, &raw).and_then(|f| local::dps(&f.payload).ok().flatten()) else { continue };
                let codes = Self::codes(&k.spec, &dps);
                if !codes.is_empty() {
                    self.status.borrow_mut().entry(id.clone()).or_default().extend(codes);
                    changed = true;
                }
            }
        }
        if changed {
            host::changed();
        }
    }

    fn heart_beats(&self) {
        let ids: Vec<String> = self.links.borrow().keys().cloned().collect();
        for id in ids {
            let Some(mut link) = self.links.borrow_mut().remove(&id) else { continue };
            let (cmd, payload) = local::heart_beat(&id);
            match Self::send(&mut link, cmd, &payload) {
                Ok(()) => self.keep(&id, link),
                Err(_) => host::unsubscribe(link.subscription),
            }
        }
    }
}

impl Driver for Tuya {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let text = |v: &Value, k: &str| v[k].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let id = text(&config, "access_id").ok_or_else(|| Error::Invalid("the Access ID is required".into()))?;
        let secret = secret.as_ref().and_then(|s| text(s, "access_secret")).ok_or_else(|| Error::Invalid("the Access Secret is required".into()))?;
        let uid = text(&config, "uid").ok_or_else(|| Error::Invalid("the UID of the app account is required".into()))?;
        if !uid.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(Error::Invalid("the UID holds letters and digits only".into()));
        }
        let base = cloud::base(&text(&config, "region").unwrap_or_default())?;
        Ok(Tuya {
            cloud: Cloud { base, id, secret },
            uid,
            known: RefCell::default(),
            status: RefCell::default(),
            list: RefCell::default(),
            listening: RefCell::default(),
            heard: RefCell::default(),
            links: RefCell::default(),
            beat: Cell::default(),
            failed: RefCell::default(),
            local: RefCell::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        let (list, _) = self.devices()?;
        self.learn(&list);
        self.listen();
        let devices = self.known.borrow().iter().flat_map(|k| k.parts.iter().map(Part::info)).collect();
        Ok(Described { model: "Tuya".into(), firmware: None, identity: Some(format!("tuya-{}", self.uid)), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let (list, from_cloud) = self.devices()?;
        self.learn(&list);
        self.listen();
        let ids: Vec<String> = self.known.borrow().iter().map(|k| k.id.clone()).collect();
        let mut local = BTreeSet::new();
        for id in ids {
            if let Some(codes) = self.read_local(&id) {
                self.status.borrow_mut().entry(id.clone()).or_default().extend(codes);
                local.insert(id);
            }
        }
        let status = self.status.borrow();
        let mut out = vec![];
        for k in self.known.borrow().iter() {
            // Without the cloud of now, only what answered on the local network is known.
            let online = local.contains(&k.id) || (from_cloud && list.iter().find(|d| d["id"].as_str() == Some(&k.id)).is_some_and(|d| d["online"].as_bool() != Some(false)));
            let Some(s) = status.get(&k.id).filter(|_| online) else { continue };
            out.extend(k.parts.iter().map(|p| (p.reference.clone(), map::state(p, &k.spec, s))));
        }
        self.local.replace(local);
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if self.known.borrow().is_empty() {
            self.describe()?;
        }
        let (id, commands) = {
            let known = self.known.borrow();
            let status = self.status.borrow();
            let (k, part) = known
                .iter()
                .find_map(|k| k.parts.iter().find(|p| p.reference == reference).map(|p| (k, p)))
                .ok_or_else(|| Error::Unsupported(format!("{reference}: unknown device")))?;
            let empty = Status::new();
            let commands = map::commands(part, &k.spec, status.get(&k.id).unwrap_or(&empty), action, params)
                .ok_or_else(|| Error::Unsupported(format!("{reference}: {trait_name}.{action}")))?;
            (k.id.clone(), commands)
        };
        if !self.act_local(&id, &commands) {
            let body = json!({"commands": commands.iter().map(|(code, value)| json!({"code": code, "value": value})).collect::<Vec<_>>()});
            self.cloud.request("POST", &format!("/v1.0/devices/{id}/commands"), Some(&body))?;
        }
        // What was asked holds until Tuya says otherwise at the next reading.
        if let Some(s) = self.status.borrow_mut().get_mut(&id) {
            for (code, value) in commands {
                s.insert(code, value);
            }
        }
        host::changed();
        Ok(())
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        if self.beat.get() == Some(subscription) {
            self.heart_beats();
        } else if self.listening.borrow().as_ref().is_some_and(|l| l.contains(&subscription)) {
            if let Some((_, datagram)) = host::heard(data) {
                self.heard_announce(datagram);
            }
        } else {
            self.heard_link(subscription, data);
        }
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        if self.known.borrow().is_empty() {
            self.describe()?;
        }
        let devices: Vec<Value> = self
            .known
            .borrow()
            .iter()
            .map(|k| {
                let heard = self.heard.borrow().get(&k.id).map(|(ip, version)| json!({"address": ip, "version": version, "connected": self.links.borrow().contains_key(&k.id)}));
                json!({"id": k.id, "name": k.name, "category": k.category, "product": k.product, "devices": k.parts.iter().map(|p| &p.reference).collect::<Vec<_>>(), "codes_left_aside": k.left, "data_points": k.spec.dps.len(), "local": heard})
            })
            .collect();
        Ok(json!({"devices": devices}))
    }
}

module!(Tuya);
