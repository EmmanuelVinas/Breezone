//! SMLIGHT SLZB adapters (SLZB-06, -06M, -06P7, -06P10, -07, -MR1, -MR2, -MR3, -Ultima…), the
//! Ethernet and Wi-Fi Zigbee, Thread and Z-Wave radios a Zigbee or Thread stack connects to, on
//! the local network: their own HTTP API, as `smlight` (Home Assistant, pysmlight) speaks it.
//!
//!   GET  /ha_info                  → {"Info": {model, MAC, sw_version, radios: [{zb_hw, zb_version, zb_type}]…}}
//!   GET  /ha_sensors               → {"Sensors": {esp32_temp, zb_temp, zb_temp2, uptime, socket_uptime,
//!                                     ethernet, wifi_connected, disable_leds, night_mode…}}
//!   GET  /api2?action=4&cmd=3      → "ok": restart the adapter (cmd 1 with `idx`: restart a radio)
//!   POST /settings/saveParams      pageId=8&disableLeds=on|off&ha=true (nightMode alike)
//!
//! The web interface may ask a user and password (HTTP Basic). A firmware older than 2.0 has no
//! `/ha_info`: it is asked to be updated.

#[cfg(test)]
mod tests;

use base64::Engine;
use breezone_module_sdk::{device, host, module, serde_json, Described, DeviceInfo, Driver, Error, Found, Result, State, Value};
use serde_json::json;
use std::cell::RefCell;

const TIMEOUT_MS: u32 = 5000;
const PAGE_LED: u32 = 8;

pub struct Smlight {
    host: String,
    auth: Option<String>,
    device_id: Option<String>,
    info: RefCell<Option<Value>>,
}

/// What a radio of the adapter is set to be.
pub fn role(zb_type: i64) -> &'static str {
    match zb_type {
        0 => "coordinateur Zigbee",
        1 => "routeur Zigbee",
        2 | 8 => "Thread",
        4 => "hub Zigbee",
        5..=7 => "Z-Wave",
        _ => "inconnu",
    }
}

/// `dd88fcaaeeff` from `DD:88:FC:AA:EE:FF`.
fn mac(info: &Value) -> Option<String> {
    info["MAC"].as_str().map(|m| m.replace([':', '-'], "").to_lowercase()).filter(|m| m.len() == 12)
}

/// A number the adapter sends as a number or as text ("39.44").
fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).filter(|n: &f64| n.is_finite())
}

fn radios(info: &Value) -> Vec<Value> {
    match info["radios"].as_array() {
        Some(r) if !r.is_empty() => r.clone(),
        // Before 2.5: one radio, at the top.
        _ => vec![json!({"chip_index": 0, "zb_hw": info["zb_hw"], "zb_version": info["zb_version"], "zb_type": info["zb_type"]})],
    }
}

impl Smlight {
    fn get(&self, path: &str) -> Result<(u16, String)> {
        let mut headers = vec![];
        if let Some(a) = &self.auth {
            headers.push(("Authorization", a.as_str()));
        }
        let a = host::request("GET", &format!("http://{}{path}", self.host), &headers, None, TIMEOUT_MS)?;
        if a.status == 401 {
            return Err(Error::Invalid("l'adaptateur SMLIGHT refuse l'utilisateur ou le mot de passe : ce sont ceux de son interface web".into()));
        }
        Ok((a.status, String::from_utf8_lossy(&a.body).into_owned()))
    }

    fn json(&self, path: &str, key: &str) -> Result<Value> {
        let (status, body) = self.get(path)?;
        if status == 404 {
            return Err(Error::Unsupported("le micrologiciel de cet adaptateur SMLIGHT est trop ancien : mettez-le à jour (2.0 ou plus) depuis son interface web".into()));
        }
        let v: Value = serde_json::from_str(&body).map_err(|_| Error::Unreachable(format!("{}: not an SMLIGHT adapter (HTTP {status})", self.host)))?;
        match v.get(key) {
            Some(x) if status == 200 && x.is_object() => Ok(x.clone()),
            _ => Err(Error::Unreachable(format!("{}: not an SMLIGHT adapter (HTTP {status})", self.host))),
        }
    }

    fn info(&self) -> Result<Value> {
        if let Some(v) = self.info.borrow().clone() {
            return Ok(v);
        }
        let v = self.json("/ha_info", "Info")?;
        if let (Some(expected), Some(found)) = (&self.device_id, mac(&v)) {
            if *expected != found {
                return Err(Error::Unreachable(format!("{} is now another SMLIGHT adapter ({found}): its address changed", self.host)));
            }
        }
        *self.info.borrow_mut() = Some(v.clone());
        Ok(v)
    }

    fn sensors(&self) -> Result<Value> {
        self.json("/ha_sensors", "Sensors").inspect_err(|e| {
            if matches!(e, Error::Unreachable(_)) {
                *self.info.borrow_mut() = None;
            }
        })
    }

    fn command(&self, cmd: u32, idx: i64) -> Result<()> {
        let extra = if idx > 0 { format!("&idx={idx}") } else { String::new() };
        let (status, body) = self.get(&format!("/api2?action=4&cmd={cmd}{extra}"))?;
        if status != 200 || body.trim() != "ok" {
            return Err(Error::Unreachable(format!("SMLIGHT: the command was refused (HTTP {status})")));
        }
        Ok(())
    }

    fn toggle(&self, key: &str, on: bool) -> Result<()> {
        let body = format!("pageId={PAGE_LED}&{key}={}&ha=true", if on { "on" } else { "off" });
        let mut headers = vec![("Content-Type", "application/x-www-form-urlencoded")];
        if let Some(a) = &self.auth {
            headers.push(("Authorization", a.as_str()));
        }
        let a = host::request("POST", &format!("http://{}/settings/saveParams", self.host), &headers, Some(body.as_bytes()), TIMEOUT_MS)?;
        match a.status {
            200 => Ok(()),
            401 => Err(Error::Invalid("l'adaptateur SMLIGHT refuse l'utilisateur ou le mot de passe : ce sont ceux de son interface web".into())),
            s => Err(Error::Unreachable(format!("SMLIGHT: HTTP {s}"))),
        }
    }

    fn devices(info: &Value, sensors: Option<&Value>) -> Vec<DeviceInfo> {
        let base = info["model"].as_str().unwrap_or("SLZB").to_string();
        let mut out = vec![];
        for (i, r) in radios(info).iter().enumerate() {
            let chip = r["zb_hw"].as_str().unwrap_or("radio");
            // A radio slot left empty (the Z-Wave module of an Ultima not fitted).
            if r["zb_type"].as_i64() == Some(-1) && r["zb_version"].as_i64() == Some(-1) && i > 0 {
                continue;
            }
            let temp = sensors.is_none_or(|s| number(&s[if i == 0 { "zb_temp" } else { "zb_temp2" }]).is_some()) && i < 2;
            let traits: &[&str] = if temp { &["environment.sensor@1"] } else { &["generic.sensor@1"] };
            out.push(device(format!("radio{i}"), "sensor", traits, format!("{base} – {chip} ({})", role(r["zb_type"].as_i64().unwrap_or(-1)))));
        }
        out.push(device("core", "sensor", &["environment.sensor@1"], format!("{base} – processeur")));
        out.push(device("client", "sensor", &["generic.sensor@1"], format!("{base} – client connecté")));
        out.push(device("link", "sensor", &["generic.sensor@1"], format!("{base} – réseau")));
        out.push(device("leds", "switch", &["generic.switch@1"], format!("{base} – voyants")));
        out.push(device("night", "switch", &["generic.switch@1"], format!("{base} – voyants en mode nuit")));
        out.push(device("restart", "other", &["generic.button@1"], format!("{base} – redémarrer")));
        for (i, _) in radios(info).iter().enumerate().filter(|(i, r)| *i == 0 || r["zb_type"].as_i64() != Some(-1)) {
            out.push(device(format!("radio{i}_restart"), "other", &["generic.button@1"], format!("{base} – redémarrer la radio {}", i + 1)));
        }
        out
    }
}

impl Driver for Smlight {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host = config["host"].as_str().map(str::trim).filter(|h| !h.is_empty()).ok_or_else(|| Error::Invalid("l'adresse de l'adaptateur SMLIGHT est requise".into()))?;
        let user = config["username"].as_str().map(str::trim).filter(|u| !u.is_empty());
        let password = secret.as_ref().and_then(|s| s["password"].as_str()).or(config["password"].as_str()).unwrap_or("");
        let auth = user.map(|u| format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{u}:{password}"))));
        let device_id = config["device_id"].as_str().map(|m| m.replace([':', '-'], "").to_lowercase()).filter(|m| !m.is_empty());
        Ok(Smlight { host: host.to_string(), auth, device_id, info: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let info = self.info()?;
        let sensors = self.sensors().ok();
        Ok(Described {
            model: format!("SMLIGHT {}", info["model"].as_str().unwrap_or("SLZB")),
            firmware: info["sw_version"].as_str().map(str::to_string),
            identity: mac(&info),
            devices: Self::devices(&info, sensors.as_ref()),
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let info = self.info()?;
        let s = self.sensors()?;
        let state = |v: Value| v.as_object().cloned().unwrap_or_default();
        let mut out = vec![];
        for (i, _) in radios(&info).iter().enumerate() {
            let key = if i == 0 { "zb_temp" } else { "zb_temp2" };
            match number(&s[key]).filter(|_| i < 2) {
                Some(t) => out.push((format!("radio{i}"), state(json!({"temperature": (t * 10.0).round() / 10.0})))),
                None => out.push((format!("radio{i}"), state(json!({"text": role(radios(&info)[i]["zb_type"].as_i64().unwrap_or(-1))})))),
            }
        }
        if let Some(t) = number(&s["esp32_temp"]) {
            out.push(("core".into(), state(json!({"temperature": (t * 10.0).round() / 10.0}))));
        }
        // A Zigbee or Thread stack holds the radio's socket open: its uptime is 0 when none does.
        let connected = ["socket_uptime", "socket2_uptime", "socket3_uptime", "otbr_uptime"].iter().any(|k| s[*k].as_i64().unwrap_or(0) > 0);
        out.push(("client".into(), state(json!({"code": if connected { "yes" } else { "no" }}))));
        let link = if s["ethernet"].as_bool() == Some(true) {
            "Ethernet"
        } else if s["wifi_connected"].as_bool() == Some(true) {
            "Wi-Fi"
        } else {
            "USB"
        };
        out.push(("link".into(), state(json!({"text": link}))));
        if let Some(off) = s["disable_leds"].as_bool() {
            out.push(("leds".into(), state(json!({"on": !off}))));
        }
        if let Some(n) = s["night_mode"].as_bool() {
            out.push(("night".into(), state(json!({"on": n}))));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let on = || params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("on is required".into()));
        match (reference, trait_name, action) {
            ("restart", "generic.button", "press") => {
                self.command(3, 0)?;
                *self.info.borrow_mut() = None;
            }
            (r, "generic.button", "press") if r.starts_with("radio") && r.ends_with("_restart") => {
                let idx: i64 = r["radio".len()..r.len() - "_restart".len()].parse().map_err(|_| Error::Unsupported(r.to_string()))?;
                self.command(1, idx)?;
            }
            ("leds", "generic.switch", "set") => self.toggle("disableLeds", !on()?)?,
            ("night", "generic.switch", "set") => self.toggle("nightMode", on()?)?,
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        let a = host::request("GET", &format!("http://{host_}/ha_info"), &[], None, 2_000).ok()?;
        let info = match a.status {
            200 => serde_json::from_slice::<Value>(&a.body).ok()?.get("Info")?.clone(),
            // Its web interface asks a password: an SMLIGHT adapter if it announced itself as one.
            401 => {
                return announced.map(|_| Found {
                    model: "SMLIGHT SLZB".into(),
                    note: Some("donnez l'utilisateur et le mot de passe de son interface web".into()),
                    ..Found::default()
                });
            }
            _ => return None,
        };
        let model = info["model"].as_str().filter(|m| m.to_uppercase().starts_with("SLZB") || m.to_uppercase().starts_with("SMHUB"))?;
        Some(Found { model: format!("SMLIGHT {model}"), device_id: mac(&info), mac: mac(&info), firmware: info["sw_version"].as_str().map(str::to_string), ..Found::default() })
    }

    fn diagnostic(&self) -> Result<Value> {
        let info = self.info()?;
        let radios: Vec<Value> =
            radios(&info).iter().map(|r| json!({"chip": r["zb_hw"], "firmware": r["zb_version"], "role": role(r["zb_type"].as_i64().unwrap_or(-1))})).collect();
        let s = self.sensors().ok();
        Ok(json!({
            "model": info["model"],
            "firmware": info["sw_version"],
            "hardware": info["hw_version"],
            "radios": radios,
            "uptime_s": s.as_ref().map(|s| s["uptime"].clone()),
            "ram_kb": s.as_ref().map(|s| s["ram_usage"].clone()),
        }))
    }
}

module!(Smlight);
