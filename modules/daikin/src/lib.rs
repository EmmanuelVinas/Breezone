//! Daikin air conditioners with a BRP069 Wi-Fi adapter (Daikin Online Controller), on the local
//! network: the adapter's HTTP API (`/common/basic_info`, `/aircon/get_control_info`…), as
//! `pydaikin` (Home Assistant) uses it. The answers are `key=value` lists; an order sends the whole
//! state (`pow`, `mode`, `stemp`, `shum`, `f_rate`, `f_dir`).

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, module, serde_json, Described, Driver, Error, Found, Result, State, Value};
use serde_json::json;
use std::cell::RefCell;
use std::collections::BTreeMap;

const TIMEOUT_MS: u32 = 5_000;

type Fields = BTreeMap<String, String>;

pub struct Daikin {
    host: String,
    mac: Option<String>,
    info: RefCell<Option<Fields>>,
}

/// `ret=OK,pow=1,…`, with the percent-encoded values decoded.
pub fn fields(text: &str) -> Fields {
    text.trim().split(',').filter_map(|kv| kv.split_once('=')).map(|(k, v)| (k.trim().to_string(), decode(v.trim()))).collect()
}

fn decode(v: &str) -> String {
    let b = v.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(x) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(x);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The modes of Breezone and the adapter's.
fn mode_of(code: &str) -> &'static str {
    match code {
        "0" | "1" | "7" => "auto",
        "2" => "dry",
        "3" => "cooling",
        "4" => "heating",
        "6" => "fan",
        _ => "auto",
    }
}

fn code_of(mode: &str) -> Option<&'static str> {
    match mode {
        "auto" => Some("1"),
        "dry" => Some("2"),
        "cooling" => Some("3"),
        "heating" => Some("4"),
        "fan" => Some("6"),
        _ => None,
    }
}

/// `f_rate`: A (auto), B (quiet), 3 to 7; as a percentage, 0 being automatic.
fn speed_of(rate: &str) -> Option<i64> {
    match rate {
        "A" => Some(0),
        "B" => Some(10),
        r => r.parse::<i64>().ok().filter(|l| (3..=7).contains(l)).map(|l| (l - 2) * 20),
    }
}

fn rate_of(speed: i64) -> String {
    match speed {
        s if s <= 0 => "A".into(),
        s if s <= 10 => "B".into(),
        s => (2 + ((s.min(100) + 19) / 20)).clamp(3, 7).to_string(),
    }
}

fn number(f: &Fields, k: &str) -> Option<f64> {
    f.get(k).and_then(|v| v.parse::<f64>().ok())
}

impl Daikin {
    fn get(&self, path: &str) -> Result<Fields> {
        let a = host::request("GET", &format!("http://{}/{path}", self.host), &[], None, TIMEOUT_MS)?;
        if a.status != 200 {
            return Err(Error::Unreachable(format!("Daikin {}: HTTP {}", self.host, a.status)));
        }
        let f = fields(&String::from_utf8_lossy(&a.body));
        match f.get("ret").map(String::as_str) {
            Some("OK") => Ok(f),
            Some(r) => Err(Error::Unsupported(format!("Daikin: {path} answers {r}"))),
            None => Err(Error::Unreachable(format!("Daikin {}: not an adapter", self.host))),
        }
    }

    fn info(&self) -> Result<Fields> {
        if let Some(i) = self.info.borrow().clone() {
            return Ok(i);
        }
        let i = self.get("common/basic_info")?;
        if let (Some(want), Some(got)) = (&self.mac, i.get("mac")) {
            if !want.eq_ignore_ascii_case(got) {
                return Err(Error::Unreachable(format!("another Daikin answers at {}", self.host)));
            }
        }
        *self.info.borrow_mut() = Some(i.clone());
        Ok(i)
    }
}

impl Driver for Daikin {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default().to_string();
        if host_.is_empty() || !host_.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':')) {
            return Err(Error::Invalid("invalid Daikin address".into()));
        }
        Ok(Daikin { host: host_, mac: config["device_id"].as_str().map(str::to_string), info: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let i = self.info()?;
        let name = i.get("name").map(|n| n.trim()).filter(|n| !n.is_empty()).unwrap_or("Daikin").to_string();
        Ok(Described {
            model: "Daikin".into(),
            firmware: i.get("ver").map(|v| v.replace('_', ".")),
            identity: i.get("mac").filter(|m| !m.is_empty()).map(|m| format!("daikin-{}", m.to_lowercase())),
            devices: vec![device("unit", "climate.zone", &["climate.zone@1"], name)],
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.info()?;
        let c = self.get("aircon/get_control_info")?;
        let s = self.get("aircon/get_sensor_info")?;
        let on = c.get("pow").map(String::as_str) == Some("1");
        let mut st = State::new();
        st.insert("on".into(), json!(on));
        st.insert("mode".into(), json!(if on { mode_of(c.get("mode").map(String::as_str).unwrap_or_default()) } else { "stop" }));
        if let Some(t) = number(&s, "htemp") {
            st.insert("room_temp".into(), json!(t));
        }
        if let Some(h) = number(&s, "hhum").filter(|h| *h > 0.0) {
            st.insert("humidity".into(), json!(h.round() as i64));
        }
        if let Some(t) = number(&c, "stemp") {
            st.insert("setpoint".into(), json!(t));
        }
        if let Some(sp) = c.get("f_rate").and_then(|r| speed_of(r)) {
            st.insert("speed".into(), json!(sp));
        }
        st.insert("demand".into(), json!(on && number(&s, "cmpfreq").unwrap_or_default() > 0.0));
        Ok(vec![("unit".into(), st)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if (reference, trait_name, action) != ("unit", "climate.zone", "set") {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        let c = self.get("aircon/get_control_info")?;
        let mut pow = c.get("pow").cloned().unwrap_or_else(|| "0".into());
        let mut mode = c.get("mode").cloned().unwrap_or_else(|| "1".into());
        if let Some(on) = params.get("on").and_then(Value::as_bool) {
            pow = if on { "1" } else { "0" }.into();
        }
        if let Some(m) = params.get("mode").and_then(Value::as_str) {
            if m == "stop" {
                pow = "0".into();
            } else {
                mode = code_of(m).ok_or_else(|| Error::Unsupported(format!("Daikin: no mode {m}")))?.into();
                pow = "1".into();
            }
        }
        // The setpoint and humidity the unit keeps for each mode (`dt3`, `dh3`…), unless given.
        let mut stemp = c.get(&format!("dt{mode}")).or(c.get("stemp")).cloned().unwrap_or_else(|| "--".into());
        let shum = c.get(&format!("dh{mode}")).or(c.get("shum")).cloned().unwrap_or_else(|| "0".into());
        if let Some(t) = params.get("setpoint").and_then(Value::as_f64) {
            if matches!(mode.as_str(), "2" | "6") {
                return Err(Error::Unsupported("Daikin: no setpoint in this mode".into()));
            }
            stemp = format!("{:.1}", (t * 2.0).round() / 2.0);
        }
        let mut f_rate = c.get("f_rate").cloned().unwrap_or_else(|| "A".into());
        if let Some(sp) = params.get("speed").and_then(Value::as_i64) {
            f_rate = rate_of(sp);
        }
        let f_dir = c.get("f_dir").cloned().unwrap_or_else(|| "0".into());
        let path = format!("aircon/set_control_info?pow={pow}&mode={mode}&stemp={stemp}&shum={shum}&f_rate={f_rate}&f_dir={f_dir}");
        self.get(&path)?;
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let me = Daikin { host: host_.to_string(), mac: None, info: RefCell::default() };
        let i = me.get("common/basic_info").ok()?;
        if i.get("type").map(String::as_str) != Some("aircon") {
            return None;
        }
        let mac = i.get("mac").map(|m| m.to_lowercase());
        let name = i.get("name").map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
        Some(Found {
            model: "Daikin".into(),
            note: name.map(|n| format!("« {n} »")),
            device_id: mac.clone(),
            mac: None,
            firmware: i.get("ver").map(|v| v.replace('_', ".")),
            ..Found::default()
        })
    }
}

module!(Daikin);
