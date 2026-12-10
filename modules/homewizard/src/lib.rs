//! HomeWizard Energy, on the local network: the P1 meter (on the smart meter's P1 port, with the
//! gas and water meters it relays), kWh meters, the Energy Socket and the water meter. Their local
//! API (`/api`, `/api/v1/data`, `/api/v1/state`), as Home Assistant uses it; it must be switched
//! on in the HomeWizard Energy app (Settings › Meters › the meter › Local API).

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, module, serde_json, Described, DeviceInfo, Driver, Error, Found, Result, State, Value};
use serde_json::json;
use std::cell::RefCell;

const TIMEOUT_MS: u32 = 5_000;

#[derive(Clone, Debug)]
struct Info {
    product: String,
    name: String,
    serial: String,
    firmware: Option<String>,
}

pub struct HomeWizard {
    host: String,
    serial: Option<String>,
    info: RefCell<Option<Info>>,
}

/// A product type and its name.
fn product_name(product: &str) -> &str {
    match product {
        "HWE-P1" => "HomeWizard P1",
        "HWE-SKT" => "HomeWizard Energy Socket",
        "HWE-WTR" => "HomeWizard compteur d'eau",
        "HWE-KWH1" | "SDM230-wifi" => "HomeWizard kWh monophasé",
        "HWE-KWH3" | "SDM630-wifi" => "HomeWizard kWh triphasé",
        "HWE-BAT" => "HomeWizard Plug-In Battery",
        _ => "HomeWizard",
    }
}

fn valid_host(h: &str) -> bool {
    !h.is_empty() && h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'))
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64()
}

impl HomeWizard {
    fn get(&self, path: &str) -> Result<Value> {
        let a = host::request("GET", &format!("http://{}/{path}", self.host), &[], None, TIMEOUT_MS)?;
        match a.status {
            200 => a.json(),
            403 => Err(Error::Invalid("the local API is off: switch it on in the HomeWizard Energy app (Settings › Meters › the meter › Local API)".into())),
            s => Err(Error::Unreachable(format!("{}: HTTP {s}", self.host))),
        }
    }

    fn info(&self) -> Result<Info> {
        if let Some(i) = self.info.borrow().clone() {
            return Ok(i);
        }
        let v = self.get("api")?;
        let product = v["product_type"].as_str().ok_or_else(|| Error::Invalid(format!("{} is not a HomeWizard device", self.host)))?.to_string();
        let serial = v["serial"].as_str().unwrap_or_default().to_lowercase();
        if let Some(expected) = &self.serial {
            if !serial.is_empty() && serial != *expected {
                return Err(Error::Unreachable(format!("{} is now another HomeWizard device ({serial}): give its new address", self.host)));
            }
        }
        let info = Info { name: product_name(&product).to_string(), product, serial, firmware: v["firmware_version"].as_str().map(str::to_string) };
        *self.info.borrow_mut() = Some(info.clone());
        Ok(info)
    }

    /// The devices of a product, from what it measures.
    fn devices(info: &Info, data: &Value) -> Vec<DeviceInfo> {
        let mut out = vec![];
        let name = info.name.clone();
        match info.product.as_str() {
            "HWE-WTR" => {
                out.push(device("water", "sensor", &["generic.sensor@1"], format!("{name} total")));
                out.push(device("flow", "sensor", &["generic.sensor@1"], format!("{name} débit")));
            }
            "HWE-SKT" => out.push(device("meter", "switch.relay", &["switch.relay@1", "energy.power@1", "energy.meter@1"], name.clone())),
            _ if data.get("active_power_w").is_some() || data.get("total_power_import_kwh").is_some() || data.get("total_power_import_t1_kwh").is_some() => {
                out.push(device("meter", "energy.power", &["energy.power@1", "energy.meter@1"], name.clone()));
            }
            _ => {}
        }
        if data.get("total_gas_m3").is_some_and(|g| !g.is_null()) {
            out.push(device("gas", "sensor", &["generic.sensor@1"], format!("{name} gaz")));
        }
        for e in data["external"].as_array().into_iter().flatten() {
            let (Some(kind), Some(id)) = (e["type"].as_str(), e["unique_id"].as_str()) else { continue };
            if kind == "gas_meter" && data.get("total_gas_m3").is_some_and(|g| !g.is_null()) {
                continue;
            }
            let label = match kind {
                "gas_meter" => "gaz",
                "water_meter" => "eau",
                "warm_water_meter" => "eau chaude",
                "heat_meter" => "chaleur",
                "inlet_heat_meter" => "chaleur entrante",
                other => other,
            };
            out.push(device(format!("external/{id}"), "sensor", &["generic.sensor@1"], format!("{name} {label}")));
        }
        out
    }
}

/// Imports and exports in kWh: the total, or the sum of the tariffs when the meter gives none.
fn energy(data: &Value, way: &str) -> Option<f64> {
    num(&data[format!("total_power_{way}_kwh")]).or_else(|| {
        let tariffs: Vec<f64> = (1..=4).filter_map(|t| num(&data[format!("total_power_{way}_t{t}_kwh")])).collect();
        (!tariffs.is_empty()).then(|| tariffs.iter().sum())
    })
}

fn sensor(value: f64, unit: &str) -> State {
    State::from_iter([("value".to_string(), json!(value)), ("unit".to_string(), json!(unit))])
}

impl Driver for HomeWizard {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default().to_string();
        if !valid_host(&host_) {
            return Err(Error::Invalid("invalid HomeWizard address".into()));
        }
        let serial = config["device_id"].as_str().map(str::to_lowercase).filter(|s| !s.is_empty());
        Ok(HomeWizard { host: host_, serial, info: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let info = self.info()?;
        let data = self.get("api/v1/data")?;
        Ok(Described {
            model: info.name.clone(),
            firmware: info.firmware.clone(),
            identity: Some(format!("homewizard-{}", info.serial)),
            devices: HomeWizard::devices(&info, &data),
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let info = self.info()?;
        let data = self.get("api/v1/data")?;
        let mut out = vec![];
        for d in HomeWizard::devices(&info, &data) {
            let mut s = State::new();
            match d.reference.as_str() {
                "meter" => {
                    if let Some(p) = num(&data["active_power_w"]) {
                        s.insert("power".into(), json!(p));
                    }
                    for (phase, key) in [("a", "l1"), ("b", "l2"), ("c", "l3")] {
                        if let Some(p) = num(&data[format!("active_power_{key}_w")]) {
                            // A single-phase meter tells L1 alone: its total says it already.
                            if data.get("active_power_l2_w").is_some() {
                                s.insert(format!("power_{phase}"), json!(p));
                            }
                        }
                    }
                    if let Some(v) = num(&data["active_voltage_l1_v"]).or_else(|| num(&data["active_voltage_v"])) {
                        s.insert("voltage".into(), json!(v));
                    }
                    if let Some(a) = num(&data["active_current_a"]).or_else(|| num(&data["active_current_l1_a"]).filter(|_| data.get("active_current_l2_a").is_none())) {
                        s.insert("current".into(), json!(a));
                    }
                    if let Some(e) = energy(&data, "import") {
                        s.insert("energy_in".into(), json!(e));
                    }
                    if let Some(e) = energy(&data, "export") {
                        s.insert("energy_out".into(), json!(e));
                    }
                    if info.product == "HWE-SKT" {
                        let state = self.get("api/v1/state")?;
                        s.insert("on".into(), json!(state["power_on"].as_bool().unwrap_or(false)));
                    }
                }
                "gas" => s = sensor(num(&data["total_gas_m3"]).unwrap_or_default(), "m³"),
                "water" => s = sensor(num(&data["total_liter_m3"]).unwrap_or_default(), "m³"),
                "flow" => s = sensor(num(&data["active_liter_lpm"]).unwrap_or_default(), "L/min"),
                r => {
                    let id = r.trim_start_matches("external/");
                    if let Some(e) = data["external"].as_array().into_iter().flatten().find(|e| e["unique_id"] == id) {
                        let unit = match e["unit"].as_str().unwrap_or_default() {
                            "m3" => "m³",
                            u => u,
                        };
                        s = sensor(num(&e["value"]).unwrap_or_default(), unit);
                    }
                }
            }
            if !s.is_empty() {
                out.push((d.reference, s));
            }
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let info = self.info()?;
        if (reference, trait_name, action, info.product.as_str()) != ("meter", "switch.relay", "set", "HWE-SKT") {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("on is required".into()))?;
        let state = self.get("api/v1/state")?;
        if state["switch_lock"].as_bool() == Some(true) {
            return Err(Error::Unsupported("the socket is locked on: unlock it in the HomeWizard Energy app".into()));
        }
        let body = json!({"power_on": on}).to_string();
        let a = host::request("PUT", &format!("http://{}/api/v1/state", self.host), &[("Content-Type", "application/json")], Some(body.as_bytes()), TIMEOUT_MS)?;
        if a.status != 200 {
            return Err(Error::Unreachable(format!("{}: HTTP {}", self.host, a.status)));
        }
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        let txt = announced.map(|a| &a["txt"]);
        let (product, serial, firmware) = match txt.and_then(|t| t["product_type"].as_str()) {
            Some(p) => (p.to_string(), txt.and_then(|t| t["serial"].as_str()).map(str::to_lowercase), None),
            None => {
                let (_, v) = host::get_json(&format!("http://{host_}/api"), 2000).ok()?;
                (v["product_type"].as_str()?.to_string(), v["serial"].as_str().map(str::to_lowercase), v["firmware_version"].as_str().map(str::to_string))
            }
        };
        let note = (product == "HWE-BAT").then(|| "pas encore pris en charge".to_string()).or(Some("API locale à activer dans l'application HomeWizard Energy".into()));
        Some(Found { model: product_name(&product).to_string(), note, device_id: serial.clone(), mac: serial, firmware, unsupported: product == "HWE-BAT", ..Found::default() })
    }
}

module!(HomeWizard);
