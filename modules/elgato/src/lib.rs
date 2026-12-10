//! Elgato Key Light, Key Light Air, Key Light Mini, Ring Light and Light Strip, on the local
//! network: the HTTP and JSON API of the light on port 9123, as `elgato` (Home Assistant) speaks
//! it. `/elgato/accessory-info` tells what it is, `/elgato/lights` gives and takes its state:
//! whites in mireds (143 to 344) for the Key Lights, hue and saturation for the Light Strip.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, module, serde_json, Described, Driver, Error, Found, Result, State, Value};
use serde_json::json;
use std::cell::RefCell;

const PORT: u16 = 9123;
const TIMEOUT_MS: u32 = 4000;
const MIN_MIRED: i64 = 143;
const MAX_MIRED: i64 = 344;

pub struct Elgato {
    host: String,
    serial: Option<String>,
    info: RefCell<Option<Value>>,
}

fn base(host: &str) -> String {
    if host.contains(':') && !host.starts_with('[') {
        format!("http://{host}/elgato")
    } else {
        format!("http://{host}:{PORT}/elgato")
    }
}

fn kelvin(mired: i64) -> i64 {
    (1_000_000.0 / mired.max(1) as f64 / 10.0).round() as i64 * 10
}

fn mired(kelvin: f64) -> i64 {
    ((1_000_000.0 / kelvin.max(1.0)).round() as i64).clamp(MIN_MIRED, MAX_MIRED)
}

/// `#rrggbb` of a hue (0–360) and saturation (0–100), at full value.
pub fn hex_of(hue: f64, saturation: f64) -> String {
    let (h, s) = (hue.rem_euclid(360.0) / 60.0, (saturation / 100.0).clamp(0.0, 1.0));
    let x = s * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as i64 {
        0 => (s, x, 0.0),
        1 => (x, s, 0.0),
        2 => (0.0, s, x),
        3 => (0.0, x, s),
        4 => (x, 0.0, s),
        _ => (s, 0.0, x),
    };
    let c = |v: f64| ((v + 1.0 - s) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", c(r), c(g), c(b))
}

/// Hue (0–360) and saturation (0–100) of `#rrggbb`.
pub fn hue_of(color: &str) -> Option<(f64, f64)> {
    let c = color.trim_start_matches('#');
    if c.len() != 6 {
        return None;
    }
    let part = |i: usize| u8::from_str_radix(c.get(i..i + 2)?, 16).ok().map(|v| f64::from(v) / 255.0);
    let (r, g, b) = (part(0)?, part(2)?, part(4)?);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let hue = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let sat = if max == 0.0 { 0.0 } else { d / max * 100.0 };
    Some(((hue * 10.0).round() / 10.0, (sat * 10.0).round() / 10.0))
}

impl Elgato {
    fn info(&self) -> Result<Value> {
        let known = self.info.borrow().clone();
        if let Some(v) = known {
            return Ok(v);
        }
        let (status, v) = host::get_json(&format!("{}/accessory-info", base(&self.host)), TIMEOUT_MS)?;
        if status != 200 {
            return Err(Error::Unreachable(format!("Elgato {}: HTTP {status}", self.host)));
        }
        if let (Some(expected), Some(serial)) = (&self.serial, v["serialNumber"].as_str()) {
            if expected != serial {
                return Err(Error::Unreachable(format!("{} is now another Elgato light ({serial}): give its new address", self.host)));
            }
        }
        *self.info.borrow_mut() = Some(v.clone());
        Ok(v)
    }

    fn light(&self) -> Result<Value> {
        let (status, v) = host::get_json(&format!("{}/lights", base(&self.host)), TIMEOUT_MS)?;
        match v["lights"].get(0) {
            Some(l) if status == 200 => Ok(l.clone()),
            _ => Err(Error::Unreachable(format!("Elgato {}: no light", self.host))),
        }
    }

    fn name(info: &Value) -> String {
        info["displayName"].as_str().map(str::trim).filter(|n| !n.is_empty()).or(info["productName"].as_str()).unwrap_or("Elgato").to_string()
    }
}

impl Driver for Elgato {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host = config["host"].as_str().map(str::trim).filter(|h| !h.is_empty()).ok_or_else(|| Error::Invalid("the address of the Elgato light is required".into()))?;
        let serial = config["device_id"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        Ok(Elgato { host: host.to_string(), serial, info: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let info = self.info()?;
        Ok(Described {
            model: info["productName"].as_str().unwrap_or("Elgato").to_string(),
            firmware: info["firmwareVersion"].as_str().map(str::to_string),
            identity: info["serialNumber"].as_str().map(|s| format!("elgato-{s}")),
            devices: vec![device("light", "light", &["light@1"], Self::name(&info))],
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.info()?;
        let l = self.light()?;
        let mut s = State::new();
        s.insert("on".into(), json!(l["on"].as_i64() == Some(1)));
        if let Some(b) = l["brightness"].as_i64() {
            s.insert("brightness".into(), json!(b.clamp(0, 100)));
        }
        if let Some(m) = l["temperature"].as_i64() {
            s.insert("color_temp".into(), json!(kelvin(m)));
            s.insert("color_temp_min".into(), json!(kelvin(MAX_MIRED)));
            s.insert("color_temp_max".into(), json!(kelvin(MIN_MIRED)));
            s.insert("mode".into(), json!("white"));
        } else if let (Some(h), Some(sat)) = (l["hue"].as_f64(), l["saturation"].as_f64()) {
            s.insert("color".into(), json!(hex_of(h, sat)));
            s.insert("mode".into(), json!("color"));
        }
        Ok(vec![("light".into(), s)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if (reference, trait_name, action) != ("light", "light", "set") {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        let now = self.light()?;
        let strip = now.get("temperature").is_none();
        let mut state = serde_json::Map::new();
        if let Some(on) = params.get("on").and_then(Value::as_bool) {
            state.insert("on".into(), json!(u8::from(on)));
        }
        if let Some(b) = params.get("brightness").and_then(Value::as_f64) {
            if b <= 0.0 {
                state.insert("on".into(), json!(0));
            } else {
                state.insert("brightness".into(), json!((b.round() as i64).clamp(1, 100)));
                state.insert("on".into(), json!(1));
            }
        }
        if let Some(c) = params.get("color").and_then(Value::as_str) {
            if !strip {
                return Err(Error::Unsupported("this Elgato light has whites only".into()));
            }
            let (h, s) = hue_of(c).ok_or_else(|| Error::Invalid(format!("{c}: not a colour")))?;
            state.extend([("hue".to_string(), json!(h)), ("saturation".to_string(), json!(s)), ("on".to_string(), json!(1))]);
        } else if let Some(k) = params.get("color_temp").and_then(Value::as_f64) {
            if strip {
                return Err(Error::Unsupported("the Light Strip takes colours".into()));
            }
            state.extend([("temperature".to_string(), json!(mired(k))), ("on".to_string(), json!(1))]);
        }
        if state.is_empty() {
            return Err(Error::Invalid("nothing to change".into()));
        }
        let body = json!({"numberOfLights": 1, "lights": [state]}).to_string();
        let a = host::request("PUT", &format!("{}/lights", base(&self.host)), &[("Content-Type", "application/json")], Some(body.as_bytes()), TIMEOUT_MS)?;
        if a.status != 200 {
            return Err(Error::Unreachable(format!("Elgato: HTTP {}", a.status)));
        }
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let (status, v) = host::get_json(&format!("{}/accessory-info", base(host_)), 2_000).ok()?;
        let product = v["productName"].as_str().filter(|_| status == 200)?;
        let mac = v["macAddress"].as_str().map(|m| m.replace(':', "").to_lowercase());
        Some(Found {
            model: product.to_string(),
            device_id: v["serialNumber"].as_str().map(str::to_string),
            firmware: v["firmwareVersion"].as_str().map(str::to_string),
            mac,
            ..Found::default()
        })
    }
}

module!(Elgato);
