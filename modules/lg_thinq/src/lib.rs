//! LG ThinQ appliances through LG's ThinQ Connect API, with a personal access token of the
//! ThinQ account (as Home Assistant does): air conditioners, purifiers, fans, dehumidifiers,
//! washers, dryers, dishwashers, ovens, robots and refrigerators. Each appliance's profile
//! (what it reads and writes) is read once and kept in the store.

mod api;
mod map;
#[cfg(test)]
mod tests;

use api::Api;
use breezone_module_sdk::{host, module, serde_json, Described, Driver, Error, Result, State, Value};
use map::Part;
use serde_json::json;
use std::cell::RefCell;

struct Known {
    id: String,
    name: String,
    kind: String,
    model: String,
    profile: Value,
    parts: Vec<Part>,
}

pub struct LgThinq {
    api: Api,
    known: RefCell<Vec<Known>>,
}

impl LgThinq {
    fn list(&self) -> Result<Vec<Value>> {
        let v = self.api.request("GET", "devices", None)?;
        Ok(v.as_array().cloned().unwrap_or_default().into_iter().filter(|d| d["deviceId"].is_string()).collect())
    }

    fn profile(&self, id: &str) -> Value {
        let key = format!("profile:{id}");
        if let Some(kept) = host::store_get(&key).and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
            return kept;
        }
        match self.api.request("GET", &format!("devices/{id}/profile"), None) {
            Ok(v) => {
                host::store_set(&key, Some(v.to_string().as_bytes()));
                v
            }
            Err(e) => {
                host::log("warn", &format!("{id}: no profile ({e:?})"));
                Value::Null
            }
        }
    }

    /// Learns the appliances of the list it does not know yet, and forgets those gone.
    fn learn(&self) -> Result<()> {
        let list = self.list()?;
        let mut known = self.known.borrow_mut();
        for d in &list {
            let id = d["deviceId"].as_str().unwrap_or_default().to_string();
            if known.iter().any(|k| k.id == id) {
                continue;
            }
            let info = &d["deviceInfo"];
            let kind = info["deviceType"].as_str().unwrap_or_default().to_string();
            let name = info["alias"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("LG").to_string();
            let profile = self.profile(&id);
            let parts = map::parts(&id, &name, &kind, &profile);
            known.push(Known { id, name, kind, model: info["modelName"].as_str().unwrap_or_default().to_string(), profile, parts });
        }
        known.retain(|k| list.iter().any(|d| d["deviceId"].as_str() == Some(&k.id)));
        Ok(())
    }
}

impl Driver for LgThinq {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let text = |v: &Value, k: &str| v[k].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let token = secret.as_ref().and_then(|s| text(s, "token")).ok_or_else(|| Error::Invalid("the personal access token is required".into()))?;
        let country = text(&config, "country").unwrap_or_else(|| "FR".into()).to_uppercase();
        if country.len() != 2 || !country.chars().all(|c| c.is_ascii_uppercase()) {
            return Err(Error::Invalid("the country is two letters (FR, BE, CH, US…)".into()));
        }
        Ok(LgThinq { api: Api::new(api::base(&country), token, country), known: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.learn()?;
        let devices = self.known.borrow().iter().flat_map(|k| k.parts.iter().map(Part::info)).collect();
        Ok(Described { model: "LG ThinQ".into(), firmware: None, identity: Some(format!("lg-thinq-{}", self.api.client)), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.learn()?;
        let mut out = vec![];
        for k in self.known.borrow().iter().filter(|k| !k.parts.is_empty()) {
            // Not connected to LG: no state, so Breezone shows it unavailable.
            let Ok(state) = self.api.request("GET", &format!("devices/{}/state", k.id), None) else { continue };
            out.extend(k.parts.iter().map(|p| (p.reference.clone(), map::state(p, &k.profile, &state))));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if self.known.borrow().is_empty() {
            self.learn()?;
        }
        let (id, orders) = {
            let known = self.known.borrow();
            let (k, part) = known
                .iter()
                .find_map(|k| k.parts.iter().find(|p| p.reference == reference).map(|p| (k, p)))
                .ok_or_else(|| Error::Unsupported(format!("{reference}: unknown appliance")))?;
            let orders = map::commands(part, &k.profile, trait_name, action, params).ok_or_else(|| Error::Unsupported(format!("{reference}: {trait_name}.{action}")))?;
            (k.id.clone(), orders)
        };
        for order in orders {
            self.api.request("POST", &format!("devices/{id}/control"), Some(&order))?;
        }
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        self.learn()?;
        let devices: Vec<Value> = self
            .known
            .borrow()
            .iter()
            .map(|k| json!({"id": k.id, "name": k.name, "type": k.kind, "model": k.model, "supported": !k.parts.is_empty(), "devices": k.parts.iter().map(|p| &p.reference).collect::<Vec<_>>()}))
            .collect();
        Ok(json!({"server": self.api.base, "country": self.api.country, "appliances": devices}))
    }
}

module!(LgThinq);
