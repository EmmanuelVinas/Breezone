//! Sonoff and the other devices of eWeLink. The account's devices and their keys come from
//! eWeLink's cloud, through the application the user declares on its developer platform; each
//! device heard announcing itself on the local network (mDNS) is then read from its announces and
//! driven directly, as Home Assistant's SonoffLAN does: faster, and still when the Internet is down.
//! The cloud answers for the others.

mod cloud;
mod local;
mod map;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{host, module, serde_json, Described, Driver, Error, Result, State, Value};
use cloud::Cloud;
use map::{Params, Part};
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

struct Known {
    id: String,
    name: String,
    uiid: i64,
    model: String,
    /// md5 of its `devicekey`: the key of its local exchanges.
    key: Option<[u8; 16]>,
    parts: Vec<Part>,
}

/// Where a device was last heard, and when.
struct Place {
    ip: String,
    port: u16,
    seq: Option<i64>,
    at: i64,
    /// Whether its announces could be read (with the key the cloud gave).
    read: bool,
}

/// While every device is heard on the local network, the cloud's list is asked this often only.
const CLOUD_EVERY_S: i64 = 600;
/// A device heard within this is on the local network (Breezone asks every minute).
const HEARD_S: i64 = 180;
const ORDER_MS: u32 = 5_000;

pub struct Sonoff {
    cloud: Cloud,
    known: RefCell<Vec<Known>>,
    params: RefCell<BTreeMap<String, Params>>,
    /// The last list of the cloud, and when it came.
    list: RefCell<Option<(i64, Vec<Value>)>>,
    watching: Cell<Option<u32>>,
    heard: RefCell<BTreeMap<String, Place>>,
    sequence: Cell<i64>,
}

fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    if getrandom::fill(&mut b).is_err() {
        let t = host::now().to_be_bytes();
        for (i, x) in b.iter_mut().enumerate() {
            *x = t[i % 8] ^ (i as u8);
        }
    }
    b
}

impl Sonoff {
    /// Heard lately on the local network.
    fn fresh(&self, id: &str) -> bool {
        self.heard.borrow().get(id).is_some_and(|p| host::now() - p.at < HEARD_S)
    }

    /// Heard lately, and its state read there: what the cloud says of it is older.
    fn read_here(&self, id: &str) -> bool {
        self.fresh(id) && self.heard.borrow().get(id).is_some_and(|p| p.read)
    }

    /// The cloud's list: kept for a while when every device is heard on the local network, and the
    /// last one when the cloud does not answer (with whether it is the cloud's of now).
    fn devices(&self) -> Result<(Vec<Value>, bool)> {
        let now = host::now();
        let kept = self.list.borrow().clone();
        if let Some((at, list)) = &kept {
            let all_local = { !self.known.borrow().is_empty() && self.known.borrow().iter().all(|k| self.read_here(&k.id)) };
            if all_local && now - at < CLOUD_EVERY_S {
                return Ok((list.clone(), false));
            }
        }
        match self.cloud.devices() {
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

    /// Learns the devices of the list, and keeps the state the cloud gives of those not heard on
    /// the local network (what a device announces is newer).
    fn learn(&self, list: &[Value], from_cloud: bool) {
        let mut known = self.known.borrow_mut();
        let mut params = self.params.borrow_mut();
        for d in list {
            let id = d["deviceid"].as_str().unwrap_or_default().to_string();
            let p = d["params"].as_object().cloned().unwrap_or_default();
            let key = d["devicekey"].as_str().filter(|k| !k.is_empty()).map(local::key);
            match known.iter_mut().find(|k| k.id == id) {
                Some(k) => k.key = key.or(k.key),
                None => {
                    let name = d["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Sonoff").to_string();
                    let uiid = d["extra"]["uiid"].as_i64().unwrap_or_default();
                    let model = [d["brandName"].as_str(), d["productModel"].as_str()].into_iter().flatten().collect::<Vec<_>>().join(" ");
                    let parts = map::parts(&id, &name, uiid, &p);
                    known.push(Known { id: id.clone(), name, uiid, model, key, parts });
                }
            }
            if from_cloud && !self.read_here(&id) {
                map::apply(params.entry(id).or_default(), &p);
            }
        }
        known.retain(|k| list.iter().any(|d| d["deviceid"].as_str() == Some(&k.id)));
    }

    /// Hears the announces of the devices, once.
    fn watch(&self) {
        if self.watching.get().is_some() {
            return;
        }
        match host::watch_mdns(local::SERVICE) {
            Ok(s) => self.watching.set(Some(s)),
            Err(e) => host::log("info", &format!("the local network is not heard ({e:?}): the cloud answers")),
        }
    }

    fn heard_announce(&self, data: &[u8]) {
        let Some(a) = host::announced(data) else { return };
        let Some(h) = local::heard(&a, |id| self.known.borrow().iter().find(|k| k.id == id).and_then(|k| k.key)) else { return };
        // Only the devices of this account: another's are none of its business.
        if !self.known.borrow().iter().any(|k| k.id == h.id) {
            return;
        }
        let newer = {
            let heard = self.heard.borrow();
            heard.get(&h.id).is_none_or(|p| h.seq.is_none() || p.seq != h.seq)
        };
        let read = h.params.is_some() || self.heard.borrow().get(&h.id).is_some_and(|p| p.read && p.seq == h.seq);
        self.heard.borrow_mut().insert(h.id.clone(), Place { ip: h.ip, port: h.port, seq: h.seq, at: host::now(), read });
        if let (true, Some(p)) = (newer, h.params) {
            map::apply(self.params.borrow_mut().entry(h.id).or_default(), &p);
            host::changed();
        }
    }

    fn next_sequence(&self) -> String {
        let s = (host::now() * 1000).max(self.sequence.get() + 1);
        self.sequence.set(s);
        s.to_string()
    }

    /// An order on the local network: false when it must go through the cloud.
    fn act_local(&self, id: &str, order: &Params) -> bool {
        if !self.fresh(id) {
            return false;
        }
        let Some(key) = self.known.borrow().iter().find(|k| k.id == id).and_then(|k| k.key) else { return false };
        let Some(url) = self.heard.borrow().get(id).map(|p| format!("http://{}:{}/zeroconf/{}", p.ip, p.port, local::command(order))) else { return false };
        let body = local::order(id, &self.next_sequence(), order, Some(&key), random()).to_string();
        let answer = host::request("POST", &url, &[("Content-Type", "application/json")], Some(body.as_bytes()), ORDER_MS).and_then(|a| a.json());
        match answer {
            Ok(v) if v["error"].as_i64() == Some(0) => true,
            Ok(v) => {
                host::log("info", &format!("{id}: the device refuses the order ({}): through the cloud", v["error"]));
                false
            }
            Err(e) => {
                host::log("info", &format!("{id}: not reached on the local network ({e:?}): through the cloud"));
                self.heard.borrow_mut().remove(id);
                false
            }
        }
    }
}

impl Driver for Sonoff {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let text = |v: &Value, k: &str| v[k].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let secret = secret.unwrap_or(Value::Null);
        let app_id = text(&config, "app_id").ok_or_else(|| Error::Invalid("the App ID is required".into()))?;
        let app_secret = text(&secret, "app_secret").ok_or_else(|| Error::Invalid("the App Secret is required".into()))?;
        let account = text(&config, "account").ok_or_else(|| Error::Invalid("the e-mail address or the phone number of the account is required".into()))?;
        let password = secret["password"].as_str().filter(|p| !p.is_empty()).ok_or_else(|| Error::Invalid("the password is required".into()))?.to_string();
        let country = text(&config, "country_code").unwrap_or_else(|| "+33".into());
        if !(country.starts_with('+') && country.len() > 1 && country[1..].chars().all(|c| c.is_ascii_digit())) {
            return Err(Error::Invalid("the country code is + and digits (+33)".into()));
        }
        let region = cloud::region(&text(&config, "region").unwrap_or_default())?;
        Ok(Sonoff {
            cloud: Cloud { app_id, app_secret, account, password, country, region },
            known: RefCell::default(),
            params: RefCell::default(),
            list: RefCell::default(),
            watching: Cell::default(),
            heard: RefCell::default(),
            sequence: Cell::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        let (list, from_cloud) = self.devices()?;
        self.learn(&list, from_cloud);
        self.watch();
        let devices = self.known.borrow().iter().flat_map(|k| k.parts.iter().map(Part::info)).collect();
        Ok(Described { model: "eWeLink".into(), firmware: None, identity: Some(format!("ewelink-{}", self.cloud.account.to_ascii_lowercase())), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let (list, from_cloud) = self.devices()?;
        self.learn(&list, from_cloud);
        self.watch();
        let params = self.params.borrow();
        let mut out = vec![];
        for k in self.known.borrow().iter() {
            // Without the cloud of now, only what is heard on the local network is known.
            let online = self.read_here(&k.id) || (from_cloud && list.iter().find(|d| d["deviceid"].as_str() == Some(&k.id)).is_some_and(|d| d["online"].as_bool() != Some(false)));
            let Some(p) = params.get(&k.id).filter(|_| online) else { continue };
            out.extend(k.parts.iter().map(|part| (part.reference.clone(), map::state(part, k.uiid, p))));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if self.known.borrow().is_empty() {
            self.describe()?;
        }
        let (id, order) = {
            let known = self.known.borrow();
            let (k, part) = known
                .iter()
                .find_map(|k| k.parts.iter().find(|p| p.reference == reference).map(|p| (k, p)))
                .ok_or_else(|| Error::Unsupported(format!("{reference}: unknown device")))?;
            (k.id.clone(), map::order(part, action, params).ok_or_else(|| Error::Unsupported(format!("{reference}: {trait_name}.{action}")))?)
        };
        if !self.act_local(&id, &order) {
            self.cloud.control(&id, &Value::Object(order.clone()))?;
        }
        // What was asked holds until the device says otherwise.
        map::apply(self.params.borrow_mut().entry(id).or_default(), &order);
        host::changed();
        Ok(())
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        if self.watching.get() == Some(subscription) {
            self.heard_announce(data);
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
                let heard = self.heard.borrow().get(&k.id).map(|p| json!({"address": format!("{}:{}", p.ip, p.port), "seq": p.seq, "heard_s_ago": host::now() - p.at}));
                let params: Vec<String> = self.params.borrow().get(&k.id).map(|p| p.keys().cloned().collect()).unwrap_or_default();
                json!({"id": k.id, "name": k.name, "uiid": k.uiid, "model": k.model, "has_key": k.key.is_some(), "devices": k.parts.iter().map(|p| &p.reference).collect::<Vec<_>>(), "params": params, "local": heard})
            })
            .collect();
        Ok(json!({"devices": devices}))
    }
}

module!(Sonoff);
