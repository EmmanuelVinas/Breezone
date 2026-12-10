//! Tesla Wall Connector (gen 3), on the local network: its API (`/api/1/vitals`, `lifetime`,
//! `version`), as Home Assistant reads it. Read only: the charge is driven by the car or the Tesla
//! app, so the power, the energy, the state and the session are measures, not a charger to drive.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Result, State, Value};
use std::cell::RefCell;

const TIMEOUT_MS: u32 = 5_000;

pub struct WallConnector {
    host: String,
    version: RefCell<Option<Value>>,
    /// The last lifetime energy read (kWh): a counter that does not answer once is not zero.
    energy: RefCell<Option<f64>>,
}

/// The state of the charge, as the Wall Connector numbers it.
pub fn status(code: i64) -> &'static str {
    match code {
        0 => "Démarrage",
        1 => "Pas de véhicule",
        2 => "Véhicule branché",
        4 => "Prêt",
        6 => "Négociation",
        7 => "Erreur",
        8 => "Charge terminée",
        9 => "Attente du véhicule",
        10 => "Charge réduite",
        11 => "En charge",
        _ => "Inconnu",
    }
}

/// JSON as the Wall Connector writes it: `nan` where it has no number.
fn parse(body: &[u8]) -> Result<Value> {
    let text = String::from_utf8_lossy(body).replace(":nan", ":null").replace(": nan", ": null");
    breezone_module_sdk::serde_json::from_str(&text).map_err(|e| Error::Invalid(format!("not JSON: {e}")))
}

fn num(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or_default()
}

fn round(x: f64, digits: i32) -> f64 {
    let p = 10f64.powi(digits);
    (x * p).round() / p
}

impl WallConnector {
    fn get(&self, path: &str) -> Result<Value> {
        let a = host::request("GET", &format!("http://{}/api/1/{path}", self.host), &[], None, TIMEOUT_MS)?;
        if a.status != 200 {
            return Err(Error::Unreachable(format!("Wall Connector {}: HTTP {}", self.host, a.status)));
        }
        parse(&a.body)
    }

    fn version(&self) -> Result<Value> {
        if let Some(v) = self.version.borrow().clone() {
            return Ok(v);
        }
        let v = self.get("version")?;
        *self.version.borrow_mut() = Some(v.clone());
        Ok(v)
    }
}

impl Driver for WallConnector {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default().to_string();
        if host_.is_empty() || !host_.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':')) {
            return Err(Error::Invalid("invalid Wall Connector address".into()));
        }
        Ok(WallConnector { host: host_, version: RefCell::default(), energy: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let v = self.version()?;
        Ok(Described {
            model: "Tesla Wall Connector".into(),
            firmware: v["firmware_version"].as_str().map(str::to_string),
            identity: v["serial_number"].as_str().map(|s| format!("twc-{}", s.to_lowercase())),
            devices: vec![
                device("charger", "energy.power", &["energy.power@1", "energy.meter@1"], "Wall Connector"),
                device("status", "sensor", &["generic.sensor@1"], "Wall Connector état"),
                device("vehicle", "sensor", &["generic.sensor@1"], "Wall Connector véhicule branché"),
                device("session", "sensor", &["generic.sensor@1"], "Wall Connector session"),
            ],
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let v = self.get("vitals")?;
        if let Some(wh) = self.get("lifetime").ok().and_then(|l| l["energy_wh"].as_f64()) {
            *self.energy.borrow_mut() = Some(round(wh / 1000.0, 3));
        }
        let phases = [("power_a", "currentA_a", "voltageA_v"), ("power_b", "currentB_a", "voltageB_v"), ("power_c", "currentC_a", "voltageC_v")];
        let mut charger = State::new();
        let mut total = 0.0;
        for (field, a, u) in phases {
            let p = round(num(&v, a) * num(&v, u), 1);
            total += p;
            charger.insert(field.into(), json!(p));
        }
        charger.insert("power".into(), json!(round(total, 1)));
        charger.insert("voltage".into(), json!(num(&v, "grid_v")));
        charger.insert("current".into(), json!(num(&v, "vehicle_current_a")));
        let state = v["evse_state"].as_i64().unwrap_or(-1);
        let status = State::from_iter([("text".to_string(), json!(status(state))), ("value".to_string(), json!(state))]);
        let vehicle = State::from_iter([("code".to_string(), json!(if v["vehicle_connected"].as_bool().unwrap_or(false) { "yes" } else { "no" }))]);
        let session = State::from_iter([("value".to_string(), json!(round(num(&v, "session_energy_wh") / 1000.0, 3))), ("unit".to_string(), json!("kWh"))]);
        let mut out = vec![("status".to_string(), status), ("vehicle".to_string(), vehicle), ("session".to_string(), session)];
        // Until the counter has answered once, the charger is not told (its meter needs it).
        if let Some(kwh) = *self.energy.borrow() {
            charger.insert("energy_in".into(), json!(kwh));
            out.insert(0, ("charger".into(), charger));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action} (the Wall Connector is read only)")))
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let a = host::request("GET", &format!("http://{host_}/api/1/version"), &[], None, 2_000).ok()?;
        let v = parse(&a.body).ok()?;
        let serial = v["serial_number"].as_str()?.to_lowercase();
        v["part_number"].as_str()?;
        Some(Found { model: "Tesla Wall Connector".into(), device_id: Some(serial), firmware: v["firmware_version"].as_str().map(str::to_string), ..Found::default() })
    }
}

module!(WallConnector);
