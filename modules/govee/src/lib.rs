//! Govee Wi-Fi lights (strips, bulbs, lamps, light bars…) with « LAN Control » turned on in the
//! Govee Home app, on the local network: Govee's LAN API, as `govee_light_local` (Home Assistant,
//! govee-local-api) speaks it. JSON datagrams:
//!
//!   → <ip>:4001  {"msg":{"cmd":"scan","data":{"account_topic":"reserve"}}}
//!   → <ip>:4003  {"msg":{"cmd":"devStatus","data":{}}}  /  turn, brightness, colorwc
//!   ← :4002      {"msg":{"cmd":"scan","data":{"ip","device","sku","wifiVersionSoft"…}}}
//!                {"msg":{"cmd":"devStatus","data":{"onOff","brightness","color":{r,g,b},"colorTemInKelvin"}}}
//!
//! The answers always go to port 4002 of the server, whoever asked: the module listens there
//! (shared with the other Govee sources) and keeps what comes from its light's address. The
//! orders get no answer.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, module, serde_json, Described, Driver, Error, Result, State, Value};
use serde_json::json;
use std::cell::RefCell;
use std::net::Ipv4Addr;

pub const SCAN_PORT: u16 = 4001;
pub const ANSWER_PORT: u16 = 4002;
pub const CONTROL_PORT: u16 = 4003;
const WAIT_MS: u32 = 1500;
/// Datagrams of other lights read before giving up on this one's answer.
const OTHERS_AT_MOST: usize = 30;
const KELVIN: (i64, i64) = (2000, 9000);

pub struct Govee {
    ip: Ipv4Addr,
    device_id: Option<String>,
    listen: RefCell<Option<u32>>,
    control: RefCell<Option<u32>>,
    info: RefCell<Option<Value>>,
}

pub fn command(cmd: &str, data: Value) -> Vec<u8> {
    json!({"msg": {"cmd": cmd, "data": data}}).to_string().into_bytes()
}

/// `#rrggbb` of `{r, g, b}`.
pub fn hex(c: &Value) -> Option<String> {
    let part = |k: &str| c[k].as_u64().map(|v| v.min(255));
    Some(format!("#{:02x}{:02x}{:02x}", part("r")?, part("g")?, part("b")?))
}

/// `{r, g, b}` of `#rrggbb`.
pub fn rgb(color: &str) -> Option<Value> {
    let c = color.trim_start_matches('#');
    let part = |i: usize| c.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok());
    (c.len() == 6).then_some(())?;
    Some(json!({"r": part(0)?, "g": part(2)?, "b": part(4)?}))
}

fn no_answer(ip: &Ipv4Addr) -> Error {
    Error::Unreachable(format!("la lumière Govee {ip} ne répond pas : activez « Contrôle LAN » dans ses réglages de l'application Govee Home, et vérifiez son adresse"))
}

impl Govee {
    fn listening(&self) -> Result<u32> {
        if let Some(s) = *self.listen.borrow() {
            return Ok(s);
        }
        let s = host::listen_udp(ANSWER_PORT)?;
        *self.listen.borrow_mut() = Some(s);
        Ok(s)
    }

    fn link(&self) -> Result<u32> {
        if let Some(s) = *self.control.borrow() {
            return Ok(s);
        }
        let s = host::udp(&format!("udp://{}:{CONTROL_PORT}", self.ip))?;
        *self.control.borrow_mut() = Some(s);
        Ok(s)
    }

    /// Sends `cmd` and waits for this light's answer to it on port 4002.
    fn ask(&self, port: u16, cmd: &str, data: Value) -> Result<Value> {
        let listen = self.listening()?;
        if port == CONTROL_PORT {
            host::send(self.link()?, &command(cmd, data))?;
        } else {
            let once = host::udp(&format!("udp://{}:{port}", self.ip))?;
            let sent = host::send(once, &command(cmd, data));
            host::unsubscribe(once);
            sent?;
        }
        for _ in 0..OTHERS_AT_MOST {
            let Ok(datagram) = host::receive(listen, WAIT_MS) else {
                break;
            };
            let Some((from, body)) = host::heard(&datagram) else {
                continue;
            };
            if from != self.ip {
                continue;
            }
            if let Ok(v) = serde_json::from_slice::<Value>(body) {
                if v["msg"]["cmd"] == cmd {
                    return Ok(v["msg"]["data"].clone());
                }
            }
        }
        Err(no_answer(&self.ip))
    }

    fn info(&self) -> Result<Value> {
        if let Some(v) = self.info.borrow().clone() {
            return Ok(v);
        }
        let v = self.ask(SCAN_PORT, "scan", json!({"account_topic": "reserve"}))?;
        if let (Some(expected), Some(found)) = (&self.device_id, v["device"].as_str()) {
            if !expected.eq_ignore_ascii_case(found) {
                return Err(Error::Unreachable(format!("{} is now another Govee light ({found}): its address changed", self.ip)));
            }
        }
        *self.info.borrow_mut() = Some(v.clone());
        Ok(v)
    }

    fn order(&self, cmd: &str, data: Value) -> Result<()> {
        host::send(self.link()?, &command(cmd, data)).inspect_err(|_| {
            *self.control.borrow_mut() = None;
        })
    }
}

impl Driver for Govee {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let ip = config["host"]
            .as_str()
            .map(str::trim)
            .filter(|h| !h.is_empty())
            .ok_or_else(|| Error::Invalid("l'adresse IP de la lumière Govee est requise".into()))?
            .parse::<Ipv4Addr>()
            .map_err(|_| Error::Invalid("l'adresse de la lumière Govee est une adresse IPv4 (192.168.1.42)".into()))?;
        let device_id = config["device_id"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        Ok(Govee { ip, device_id, listen: RefCell::default(), control: RefCell::default(), info: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let info = self.info()?;
        let sku = info["sku"].as_str().unwrap_or("Govee");
        Ok(Described {
            model: format!("Govee {sku}"),
            firmware: info["wifiVersionSoft"].as_str().map(str::to_string),
            identity: info["device"].as_str().map(|d| format!("govee-{}", d.replace(':', "").to_lowercase())),
            devices: vec![device("light", "light", &["light@1"], format!("Govee {sku}"))],
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.info()?;
        let d = self.ask(CONTROL_PORT, "devStatus", json!({})).inspect_err(|_| {
            *self.info.borrow_mut() = None;
        })?;
        let mut s = State::new();
        s.insert("on".into(), json!(d["onOff"].as_i64() == Some(1)));
        if let Some(b) = d["brightness"].as_i64() {
            s.insert("brightness".into(), json!(b.clamp(0, 100)));
        }
        s.insert("color_temp_min".into(), json!(KELVIN.0));
        s.insert("color_temp_max".into(), json!(KELVIN.1));
        match d["colorTemInKelvin"].as_i64().filter(|k| *k > 0) {
            Some(k) => {
                s.insert("color_temp".into(), json!(k.clamp(KELVIN.0, KELVIN.1)));
                s.insert("mode".into(), json!("white"));
            }
            None => {
                if let Some(c) = hex(&d["color"]) {
                    s.insert("color".into(), json!(c));
                }
                s.insert("mode".into(), json!("color"));
            }
        }
        Ok(vec![("light".into(), s)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if (reference, trait_name, action) != ("light", "light", "set") {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        let mut orders: Vec<(&str, Value)> = vec![];
        let mut on = params.get("on").and_then(Value::as_bool);
        if let Some(c) = params.get("color").and_then(Value::as_str) {
            let color = rgb(c).ok_or_else(|| Error::Invalid(format!("{c}: not a colour")))?;
            orders.push(("colorwc", json!({"color": color, "colorTemInKelvin": 0})));
            on.get_or_insert(true);
        } else if let Some(k) = params.get("color_temp").and_then(Value::as_f64) {
            orders.push(("colorwc", json!({"color": {"r": 0, "g": 0, "b": 0}, "colorTemInKelvin": (k.round() as i64).clamp(KELVIN.0, KELVIN.1)})));
            on.get_or_insert(true);
        }
        if let Some(b) = params.get("brightness").and_then(Value::as_f64) {
            if b <= 0.0 {
                on = Some(false);
            } else {
                orders.push(("brightness", json!({"value": (b.round() as i64).clamp(1, 100)})));
                on.get_or_insert(true);
            }
        }
        match on {
            // Turned on first, so that the light takes the rest; turned off last.
            Some(true) => orders.insert(0, ("turn", json!({"value": 1}))),
            Some(false) => orders.push(("turn", json!({"value": 0}))),
            None => {}
        }
        if orders.is_empty() {
            return Err(Error::Invalid("nothing to change".into()));
        }
        for (cmd, data) in orders {
            self.order(cmd, data)?;
        }
        host::changed();
        Ok(())
    }

    fn on_message(&self, _subscription: u32, _data: &[u8]) -> Result<()> {
        // What comes between two calls: the other lights' answers, or a late one of this light.
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let info = self.info()?;
        Ok(
            json!({"sku": info["sku"], "ble_hardware": info["bleVersionHard"], "ble_software": info["bleVersionSoft"], "wifi_hardware": info["wifiVersionHard"], "wifi_software": info["wifiVersionSoft"]}),
        )
    }
}

module!(Govee);
