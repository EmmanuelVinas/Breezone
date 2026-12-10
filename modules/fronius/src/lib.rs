//! Fronius solar inverters (with a Datamanager, or GEN24 and Tauro), on the local network: the
//! Solar API v1, as `pyfronius` (Home Assistant) uses it. One request (`GetPowerFlowRealtimeData`)
//! gives the production of each inverter, the grid, the house and the battery; the inverters'
//! names come from `GetInverterInfo`. Read only. The house's consumption is not a device: Breezone
//! works it out from the grid, the production and the battery.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, module, serde_json, Described, DeviceInfo, Driver, Error, Found, Result, State, Value};
use serde_json::json;
use std::cell::RefCell;

const TIMEOUT_MS: u32 = 5_000;

pub struct Fronius {
    host: String,
    /// The inverters' names, by their number, read once.
    names: RefCell<Option<Vec<(String, String, String)>>>,
}

/// `&#80;&#114;…` (how a Datamanager writes names) and the usual entities, as text.
pub fn decode(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let after = &rest[i..];
        let Some(end) = after.find(';') else {
            out.push_str(after);
            return out;
        };
        let entity = &after[1..end];
        let c = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            e if e.starts_with("#x") => u32::from_str_radix(&e[2..], 16).ok().and_then(char::from_u32),
            e if e.starts_with('#') => e[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match c {
            Some(c) => out.push(c),
            None => out.push_str(&after[..=end]),
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out.trim().to_string()
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v["Value"].as_f64())
}

fn kwh(wh: Option<f64>) -> Option<f64> {
    wh.map(|w| (w / 10.0).round() / 100.0)
}

impl Fronius {
    fn get(&self, path: &str) -> Result<Value> {
        let a = host::request("GET", &format!("http://{}/solar_api/{path}", self.host), &[], None, TIMEOUT_MS)?;
        if a.status != 200 {
            return Err(Error::Unreachable(format!("{}: HTTP {}", self.host, a.status)));
        }
        let v = a.json()?;
        match v["Head"]["Status"]["Code"].as_i64() {
            Some(0) | None => Ok(v["Body"]["Data"].clone()),
            Some(code) => Err(Error::Unreachable(format!("Fronius: {code} {}", v["Head"]["Status"]["Reason"].as_str().unwrap_or_default()))),
        }
    }

    /// The inverters: (number, name, unique id).
    fn inverters(&self) -> Result<Vec<(String, String, String)>> {
        if let Some(n) = self.names.borrow().clone() {
            return Ok(n);
        }
        let data = self.get("v1/GetInverterInfo.cgi")?;
        let mut list: Vec<(String, String, String)> = data
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, i)| i["Show"].as_i64() != Some(0))
            .map(|(n, i)| {
                let name = i["CustomName"].as_str().map(decode).filter(|s| !s.is_empty()).unwrap_or_else(|| format!("Onduleur {n}"));
                let id = i["UniqueID"].as_str().map(str::to_string).or_else(|| i["UniqueID"].as_i64().map(|u| u.to_string())).unwrap_or_else(|| n.clone());
                (n.clone(), name, id)
            })
            .collect();
        list.sort_by_key(|(n, ..)| n.parse::<u32>().unwrap_or(u32::MAX));
        *self.names.borrow_mut() = Some(list.clone());
        Ok(list)
    }

    fn devices(&self, flow: &Value) -> Result<Vec<DeviceInfo>> {
        let site = &flow["Site"];
        let mut out: Vec<DeviceInfo> =
            self.inverters()?.into_iter().map(|(n, name, _)| device(format!("inverter:{n}"), "solar.inverter", &["energy.power@1", "solar.inverter@1"], name)).collect();
        if !site["P_Grid"].is_null() {
            out.push(device("grid", "energy.power", &["energy.power@1"], "Fronius réseau"));
        }
        if flow["Inverters"].as_object().into_iter().flatten().any(|(_, i)| !i["SOC"].is_null()) {
            out.push(device("battery", "energy.battery", &["energy.power@1", "energy.battery@1"], "Fronius batterie"));
        }
        Ok(out)
    }
}

impl Driver for Fronius {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default().to_string();
        if host_.is_empty() || !host_.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':')) {
            return Err(Error::Invalid("invalid Fronius address".into()));
        }
        Ok(Fronius { host: host_, names: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let flow = self.get("v1/GetPowerFlowRealtimeData.fcgi")?;
        let devices = self.devices(&flow)?;
        let identity = self.inverters()?.first().map(|(_, _, id)| format!("fronius-{id}"));
        Ok(Described { model: "Fronius".into(), firmware: None, identity, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let flow = self.get("v1/GetPowerFlowRealtimeData.fcgi")?;
        let site = &flow["Site"];
        let mut out = vec![];
        for d in self.devices(&flow)? {
            let mut s = State::new();
            match d.reference.as_str() {
                "grid" => {
                    s.insert("power".into(), json!(num(&site["P_Grid"]).unwrap_or_default()));
                }
                "battery" => {
                    let soc = flow["Inverters"].as_object().into_iter().flatten().find_map(|(_, i)| num(&i["SOC"])).unwrap_or_default();
                    s.insert("soc".into(), json!(soc.round() as i64));
                    // P_Akku: positive when the battery gives, negative when it charges.
                    let akku = num(&site["P_Akku"]).unwrap_or_default();
                    let status = if akku > 10.0 {
                        "discharging"
                    } else if akku < -10.0 {
                        "charging"
                    } else {
                        "idle"
                    };
                    s.insert("status".into(), json!(status));
                    s.insert("output_power".into(), json!(akku.max(0.0)));
                    // Breezone counts a battery's power positive when it charges.
                    s.insert("power".into(), json!(-akku));
                }
                r => {
                    let n = r.trim_start_matches("inverter:");
                    let inv = &flow["Inverters"][n];
                    // At night an inverter sleeps and says nothing: no power.
                    s.insert("power".into(), json!(num(&inv["P"]).unwrap_or_default().max(0.0)));
                    let single = self.inverters()?.len() == 1;
                    let today = kwh(num(&inv["E_Day"]).or_else(|| num(&site["E_Day"]).filter(|_| single)));
                    s.insert("energy_today".into(), json!(today.unwrap_or_default()));
                    if let Some(total) = kwh(num(&inv["E_Total"]).or_else(|| num(&site["E_Total"]).filter(|_| single))) {
                        s.insert("energy_total".into(), json!(total));
                    }
                    s.insert("panels".into(), json!(0));
                }
            }
            out.push((d.reference, s));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action} (Fronius is read only)")))
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let (_, v) = host::get_json(&format!("http://{host_}/solar_api/GetAPIVersion.cgi"), 2_000).ok()?;
        let version = v["APIVersion"].as_i64()?;
        let me = Fronius { host: host_.to_string(), names: RefCell::default() };
        let inverters = me.inverters().unwrap_or_default();
        let model = inverters.first().map(|(_, n, _)| format!("Fronius {n}")).unwrap_or_else(|| "Fronius".into());
        Some(Found { model, device_id: inverters.first().map(|(_, _, id)| id.clone()), unsupported: version < 1, ..Found::default() })
    }
}

module!(Fronius);
