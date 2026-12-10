//! Yeelight bulbs, strips and ceiling lights, on the local network: JSON lines on TCP port 55443,
//! as `python-yeelight` (Home Assistant) does. « LAN Control » must be on in the Yeelight app.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, module, serde_json, Described, Driver, Error, Found, ReadUntil, Result, State, Value};
use serde_json::json;
use std::cell::Cell;

const PORT: u16 = 55443;
const TIMEOUT_MS: u32 = 3_000;
/// How long a change takes: Yeelight's « smooth » effect, in milliseconds.
const SMOOTH_MS: i64 = 300;
const PROPS: &[&str] = &["power", "bright", "ct", "rgb", "color_mode", "name", "bg_power", "bg_bright", "bg_ct", "bg_rgb", "bg_lmode"];

pub struct Yeelight {
    host: String,
    sent: Cell<u64>,
}

fn port_of(host: &str) -> String {
    if host.contains(':') {
        host.to_string()
    } else {
        format!("{host}:{PORT}")
    }
}

/// What a light says: its properties by name.
pub struct Props(Vec<(String, String)>);

impl Props {
    fn get(&self, name: &str) -> Option<&str> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str()).filter(|v| !v.is_empty())
    }
    fn num(&self, name: &str) -> Option<i64> {
        self.get(name)?.parse().ok()
    }
}

/// The state of one light (`bg_` for the ambient light of a ceiling light).
fn light_state(p: &Props, prefix: &str) -> State {
    let key = |k: &str| format!("{prefix}{k}");
    let mut s = State::new();
    s.insert("on".into(), json!(p.get(&key("power")) == Some("on")));
    if let Some(b) = p.num(&key("bright")) {
        s.insert("brightness".into(), json!(b.clamp(0, 100)));
    }
    let color = p.get(&key("rgb")).is_some();
    if p.get(&key("ct")).is_some() {
        s.insert("color_temp_min".into(), json!(if color { 1700 } else { 2700 }));
        s.insert("color_temp_max".into(), json!(6500));
    }
    let mode = p.num(&key(if prefix.is_empty() { "color_mode" } else { "lmode" }));
    match (mode, p.num(&key("rgb")), p.num(&key("ct"))) {
        (Some(1 | 3), Some(rgb), _) if color => {
            s.insert("color".into(), json!(format!("#{:06x}", rgb & 0xff_ffff)));
            s.insert("mode".into(), json!("color"));
        }
        (_, _, Some(ct)) => {
            s.insert("color_temp".into(), json!(ct));
            s.insert("mode".into(), json!("white"));
        }
        _ => {}
    }
    s
}

impl Yeelight {
    /// A method and its result.
    fn call(&self, method: &str, params: Value) -> Result<Vec<Value>> {
        self.sent.set(self.sent.get() + 1);
        let id = self.sent.get();
        let line = format!("{}\r\n", json!({"id": id, "method": method, "params": params}));
        let answer = host::exchange(&format!("tcp://{}", port_of(&self.host)), line.as_bytes(), ReadUntil::Idle(300), TIMEOUT_MS)?;
        // Notifications of changes may come before the answer, one JSON per line.
        let reply = String::from_utf8_lossy(&answer).lines().filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok()).find(|v| v["id"] == id);
        let v = reply.ok_or_else(|| Error::Unreachable(format!("no answer from the Yeelight at {} (LAN Control on in the Yeelight app?)", self.host)))?;
        if let Some(e) = v.get("error") {
            return Err(Error::Unsupported(format!("{method}: {}", e["message"].as_str().unwrap_or("refused"))));
        }
        Ok(v["result"].as_array().cloned().unwrap_or_default())
    }

    fn props(&self) -> Result<Props> {
        let r = self.call("get_prop", json!(PROPS))?;
        Ok(Props(PROPS.iter().zip(r).map(|(n, v)| (n.to_string(), v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string()))).collect()))
    }
}

impl Driver for Yeelight {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default().to_string();
        if host_.is_empty() || !host_.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':')) {
            return Err(Error::Invalid("invalid Yeelight address".into()));
        }
        Ok(Yeelight { host: host_, sent: Cell::new(0) })
    }

    fn describe(&self) -> Result<Described> {
        let p = self.props()?;
        let name = p.get("name").map(str::to_string).unwrap_or_else(|| "Yeelight".into());
        let mut devices = vec![device("light", "light", &["light@1"], name.clone())];
        if p.get("bg_power").is_some() {
            devices.push(device("ambient", "light", &["light@1"], format!("{name} ambiance")));
        }
        Ok(Described { model: "Yeelight".into(), firmware: None, identity: Some(format!("yeelight-{}", self.host)), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let p = self.props()?;
        let mut out = vec![("light".to_string(), light_state(&p, ""))];
        if p.get("bg_power").is_some() {
            out.push(("ambient".into(), light_state(&p, "bg_")));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let bg = match (reference, trait_name, action) {
            ("light", "light", "set") => "",
            ("ambient", "light", "set") => "bg_",
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        };
        let m = |name: &str| format!("{bg}{name}");
        let mut calls: Vec<(String, Value)> = vec![];
        let on = params.get("on").and_then(Value::as_bool);
        let bright = params.get("brightness").and_then(Value::as_f64);
        let changes_light = params.contains_key("color") || params.contains_key("color_temp") || bright.is_some_and(|b| b > 0.0);
        if on == Some(false) || bright.is_some_and(|b| b <= 0.0) {
            calls.push((m("set_power"), json!(["off", "smooth", SMOOTH_MS])));
        } else if on == Some(true) || changes_light {
            calls.push((m("set_power"), json!(["on", "smooth", SMOOTH_MS])));
        }
        if let Some(color) = params.get("color").and_then(Value::as_str) {
            let rgb = i64::from_str_radix(color.trim_start_matches('#'), 16).map_err(|_| Error::Invalid(format!("{color}: not a colour")))?;
            calls.push((m("set_rgb"), json!([rgb, "smooth", SMOOTH_MS])));
        } else if let Some(k) = params.get("color_temp").and_then(Value::as_f64) {
            calls.push((m("set_ct_abx"), json!([(k.round() as i64).clamp(1700, 6500), "smooth", SMOOTH_MS])));
        }
        if let Some(b) = bright.filter(|b| *b > 0.0) {
            calls.push((m("set_bright"), json!([(b.round() as i64).clamp(1, 100), "smooth", SMOOTH_MS])));
        }
        if calls.is_empty() {
            return Err(Error::Invalid("nothing to change".into()));
        }
        for (method, p) in calls {
            self.call(&method, p)?;
        }
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let me = Yeelight { host: host_.to_string(), sent: Cell::new(0) };
        let p = me.props().ok()?;
        let note = p.get("name").map(|n| format!("« {n} »"));
        Some(Found { model: "Yeelight".into(), note, ..Found::default() })
    }
}

module!(Yeelight);
