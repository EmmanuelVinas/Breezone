//! Tuya, Smart Life and the many brands sold with their app, through Tuya's cloud: the project
//! of Tuya's developer platform to which the app's account is linked (as Gladys Assistant does).
//! One request lists the devices with their status; each device's specification gives the
//! ranges and scales of its codes, kept in the store.

mod cloud;
mod map;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{host, module, serde_json, Described, Driver, Error, Result, State, Value};
use cloud::Cloud;
use map::{Part, Spec, Status};
use serde_json::json;
use std::cell::RefCell;
use std::collections::BTreeMap;

struct Known {
    id: String,
    name: String,
    category: String,
    product: String,
    spec: Spec,
    parts: Vec<Part>,
    left: Vec<String>,
}

pub struct Tuya {
    cloud: Cloud,
    uid: String,
    known: RefCell<Vec<Known>>,
    status: RefCell<BTreeMap<String, Status>>,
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

    fn spec(&self, id: &str) -> Spec {
        let key = format!("spec:{id}");
        if let Some(kept) = host::store_get(&key).and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
            return Spec::of(&kept);
        }
        match self.cloud.request("GET", &format!("/v1.0/devices/{id}/specifications"), None) {
            Ok(v) => {
                let kept = json!({"status": v["status"], "functions": v["functions"]});
                host::store_set(&key, Some(kept.to_string().as_bytes()));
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
                known.push(Known { id: id.clone(), name, category, product: d["product_name"].as_str().unwrap_or_default().to_string(), spec, parts, left });
            }
            status.insert(id, s);
        }
        known.retain(|k| list.iter().any(|d| d["id"].as_str() == Some(&k.id)));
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
        Ok(Tuya { cloud: Cloud { base, id, secret }, uid, known: RefCell::default(), status: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let list = self.list()?;
        self.learn(&list);
        let devices = self.known.borrow().iter().flat_map(|k| k.parts.iter().map(Part::info)).collect();
        Ok(Described { model: "Tuya".into(), firmware: None, identity: Some(format!("tuya-{}", self.uid)), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let list = self.list()?;
        self.learn(&list);
        let status = self.status.borrow();
        let mut out = vec![];
        for k in self.known.borrow().iter() {
            let online = list.iter().find(|d| d["id"].as_str() == Some(&k.id)).is_some_and(|d| d["online"].as_bool() != Some(false));
            let Some(s) = status.get(&k.id).filter(|_| online) else { continue };
            out.extend(k.parts.iter().map(|p| (p.reference.clone(), map::state(p, &k.spec, s))));
        }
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
        let body = json!({"commands": commands.iter().map(|(code, value)| json!({"code": code, "value": value})).collect::<Vec<_>>()});
        self.cloud.request("POST", &format!("/v1.0/devices/{id}/commands"), Some(&body))?;
        // What was asked holds until Tuya says otherwise at the next reading.
        if let Some(s) = self.status.borrow_mut().get_mut(&id) {
            for (code, value) in commands {
                s.insert(code, value);
            }
        }
        host::changed();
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
            .map(|k| json!({"id": k.id, "name": k.name, "category": k.category, "product": k.product, "devices": k.parts.iter().map(|p| &p.reference).collect::<Vec<_>>(), "codes_left_aside": k.left}))
            .collect();
        Ok(json!({"devices": devices}))
    }
}

module!(Tuya);
