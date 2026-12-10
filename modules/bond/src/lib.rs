//! Bond Bridge and the fans, shades, fireplaces and lights it drives by radio or infrared, on the
//! local network: the Bond local API (HTTP and JSON, a token in `BOND-Token`), as `bond-async`
//! (Home Assistant) speaks it. `/v2/devices` lists the devices; each one's `actions` tell what it
//! takes, its `state` what the Bridge believes it is (a remote is one way: the Bridge follows
//! the orders it sent, and those of the remote it hears).
//!
//! The token is read from `/v2/token`, open in the 10 minutes after the Bridge is powered up.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, module, serde_json, Described, Driver, Error, Found, Paired, PairedSource, Result, State, Value};
use serde_json::json;
use std::cell::RefCell;

const TIMEOUT_MS: u32 = 5000;

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub actions: Vec<String>,
    pub max_speed: i64,
}

impl Device {
    pub fn has(&self, action: &str) -> bool {
        self.actions.iter().any(|a| a == action)
    }
    fn fan(&self) -> bool {
        self.kind == "CF" && (self.has("SetSpeed") || self.has("TurnOn"))
    }
    fn light(&self) -> bool {
        self.has("TurnLightOn") || self.kind == "LT" && self.has("TurnOn")
    }
    fn cover(&self) -> bool {
        self.kind == "MS" && (self.has("Open") || self.has("SetPosition"))
    }
    /// A fireplace or another device switched on and off.
    fn power(&self) -> bool {
        !matches!(self.kind.as_str(), "CF" | "MS" | "LT") && self.has("TurnOn") && self.has("TurnOff")
    }
}

pub struct Bond {
    host: String,
    token: String,
    bond_id: Option<String>,
    devices: RefCell<Option<Vec<Device>>>,
}

fn valid_host(h: &str) -> bool {
    !h.is_empty() && h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'))
}

/// A device's part, from its reference (`fan:ab12`).
fn split(reference: &str) -> Option<(&str, &str)> {
    reference.split_once(':')
}

fn int(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_f64().map(|f| f.round() as i64))
}

impl Bond {
    fn get(&self, path: &str) -> Result<Value> {
        let a = host::request("GET", &format!("http://{}{path}", self.host), &[("BOND-Token", self.token.as_str())], None, TIMEOUT_MS)?;
        match a.status {
            200 => a.json(),
            401 => Err(Error::Unreachable("the Bond Bridge refuses its token: add it again".into())),
            s => Err(Error::Unreachable(format!("Bond {path}: HTTP {s}"))),
        }
    }

    fn action(&self, id: &str, action: &str, argument: Option<Value>) -> Result<()> {
        let body = match argument {
            Some(a) => json!({"argument": a}),
            None => json!({}),
        }
        .to_string();
        let path = format!("/v2/devices/{id}/actions/{action}");
        let a = host::request(
            "PUT",
            &format!("http://{}{path}", self.host),
            &[("BOND-Token", self.token.as_str()), ("Content-Type", "application/json")],
            Some(body.as_bytes()),
            TIMEOUT_MS,
        )?;
        if !(200..300).contains(&a.status) {
            return Err(Error::Unreachable(format!("Bond {action}: HTTP {}", a.status)));
        }
        host::changed();
        Ok(())
    }

    /// The Bridge it is, checked against the one it was added for.
    fn version(&self) -> Result<Value> {
        let v = self.get("/v2/sys/version")?;
        if let (Some(expected), Some(id)) = (&self.bond_id, v["bondid"].as_str()) {
            if expected != id {
                return Err(Error::Unreachable(format!("{} is now another Bond ({id}): give its new address", self.host)));
            }
        }
        Ok(v)
    }

    fn list(&self) -> Result<Vec<Device>> {
        let ids = self.get("/v2/devices")?;
        let mut out = vec![];
        for id in ids.as_object().into_iter().flat_map(|o| o.keys()).filter(|k| !k.starts_with('_')) {
            let d = self.get(&format!("/v2/devices/{id}"))?;
            let max_speed = if d["actions"].as_array().is_some_and(|a| a.iter().any(|x| x == "SetSpeed")) {
                self.get(&format!("/v2/devices/{id}/properties")).ok().and_then(|p| int(&p["max_speed"])).filter(|n| *n > 0).unwrap_or(3)
            } else {
                3
            };
            out.push(Device {
                id: id.clone(),
                name: d["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or(id).to_string(),
                kind: d["type"].as_str().unwrap_or_default().to_string(),
                actions: d["actions"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect(),
                max_speed,
            });
        }
        out.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
        *self.devices.borrow_mut() = Some(out.clone());
        Ok(out)
    }

    fn devices(&self) -> Result<Vec<Device>> {
        let known = self.devices.borrow().clone();
        match known {
            Some(d) => Ok(d),
            None => self.list(),
        }
    }

    fn find(&self, id: &str) -> Result<Device> {
        self.devices()?.into_iter().find(|d| d.id == id).ok_or_else(|| Error::Invalid(format!("{id}: no such Bond device")))
    }
}

/// The states of one device's parts.
pub fn states(d: &Device, s: &Value) -> Vec<(String, State)> {
    let mut out = vec![];
    let put = |m: &mut State, k: &str, v: Value| {
        m.insert(k.to_string(), v);
    };
    if d.fan() {
        let mut m = State::new();
        let on = int(&s["power"]) == Some(1);
        put(&mut m, "on", json!(on));
        if d.has("SetSpeed") {
            let speed = int(&s["speed"]).unwrap_or(0);
            put(&mut m, "speed", json!(if on { (speed * 100 / d.max_speed.max(1)).clamp(0, 100) } else { 0 }));
        }
        if d.has("SetDirection") {
            match int(&s["direction"]) {
                Some(1) => put(&mut m, "direction", json!("forward")),
                Some(-1) => put(&mut m, "direction", json!("reverse")),
                _ => {}
            }
        }
        out.push((format!("fan:{}", d.id), m));
    }
    if d.light() {
        let mut m = State::new();
        let key = if d.kind == "LT" && !d.has("TurnLightOn") { "power" } else { "light" };
        put(&mut m, "on", json!(int(&s[key]) == Some(1)));
        if d.has("SetBrightness") {
            if let Some(b) = int(&s["brightness"]) {
                put(&mut m, "brightness", json!(b.clamp(0, 100)));
            }
        }
        out.push((format!("light:{}", d.id), m));
    }
    if d.cover() {
        let mut m = State::new();
        // The Bridge counts from open (0) to closed (100).
        let position = match int(&s["position"]) {
            Some(p) => 100 - p.clamp(0, 100),
            None => {
                if int(&s["open"]) == Some(1) {
                    100
                } else {
                    0
                }
            }
        };
        put(&mut m, "position", json!(position));
        put(&mut m, "stoppable", json!(d.has("Hold")));
        out.push((format!("cover:{}", d.id), m));
    }
    if d.power() {
        out.push((format!("power:{}", d.id), State::from_iter([("on".to_string(), json!(int(&s["power"]) == Some(1)))])));
    }
    out
}

impl Driver for Bond {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default().to_string();
        if !valid_host(&host_) {
            return Err(Error::Invalid("invalid Bond address".into()));
        }
        let token = secret.as_ref().and_then(Value::as_str).map(str::trim).unwrap_or_default().to_string();
        if token.is_empty() || !token.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(Error::Invalid("the Bond Bridge is not paired".into()));
        }
        Ok(Bond { host: host_, token, bond_id: config["device_id"].as_str().map(str::to_string), devices: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let v = self.version()?;
        let mut devices = vec![];
        for d in self.list()? {
            if d.fan() {
                devices.push(device(format!("fan:{}", d.id), "fan", &["fan@1"], d.name.clone()));
            }
            if d.light() {
                let name = if d.fan() { format!("{} lumière", d.name) } else { d.name.clone() };
                devices.push(device(format!("light:{}", d.id), "light", &["light@1"], name));
            }
            if d.cover() {
                devices.push(device(format!("cover:{}", d.id), "shutter", &["cover.position@1"], d.name.clone()));
            }
            if d.power() {
                devices.push(device(format!("power:{}", d.id), "switch.relay", &["switch.relay@1"], d.name.clone()));
            }
        }
        let model = v["model"].as_str().map(|m| format!("Bond {m}")).unwrap_or_else(|| "Bond Bridge".into());
        Ok(Described { model, firmware: v["fw_ver"].as_str().map(str::to_string), identity: v["bondid"].as_str().map(|id| format!("bond-{id}")), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut out = vec![];
        for d in self.devices()? {
            let s = self.get(&format!("/v2/devices/{}/state", d.id))?;
            out.extend(states(&d, &s));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let (part, id) = split(reference).ok_or_else(|| Error::Invalid(format!("{reference}: unknown device")))?;
        let d = self.find(id)?;
        let on = params.get("on").and_then(Value::as_bool);
        match (part, trait_name, action) {
            ("fan", "fan", "set") if d.fan() => {
                let speed = params.get("speed").and_then(Value::as_f64);
                if on == Some(false) || speed.is_some_and(|s| s <= 0.0) {
                    return self.action(id, "TurnOff", None);
                }
                if let Some(dir) = params.get("direction").and_then(Value::as_str) {
                    self.action(id, "SetDirection", Some(json!(if dir == "reverse" { -1 } else { 1 })))?;
                }
                match speed {
                    Some(s) if d.has("SetSpeed") => {
                        let n = ((s / 100.0 * d.max_speed as f64).ceil() as i64).clamp(1, d.max_speed);
                        self.action(id, "SetSpeed", Some(json!(n)))
                    }
                    _ if on == Some(true) => self.action(id, "TurnOn", None),
                    _ if params.contains_key("direction") => Ok(()),
                    _ => Err(Error::Invalid("nothing to change".into())),
                }
            }
            ("light", "light", "set") if d.light() => {
                let (turn_on, turn_off) = if d.has("TurnLightOn") { ("TurnLightOn", "TurnLightOff") } else { ("TurnOn", "TurnOff") };
                match (on, params.get("brightness").and_then(Value::as_f64)) {
                    (Some(false), _) => self.action(id, turn_off, None),
                    (_, Some(b)) if b <= 0.0 => self.action(id, turn_off, None),
                    (_, Some(b)) if d.has("SetBrightness") => self.action(id, "SetBrightness", Some(json!((b.round() as i64).clamp(1, 100)))),
                    (Some(true), _) => self.action(id, turn_on, None),
                    _ => Err(Error::Invalid("nothing to change".into())),
                }
            }
            ("cover", "cover.position", "set") if d.cover() => {
                let p = params.get("position").and_then(Value::as_f64).ok_or_else(|| Error::Invalid("position is required".into()))?;
                let p = (p.round() as i64).clamp(0, 100);
                if d.has("SetPosition") && p > 0 && p < 100 {
                    self.action(id, "SetPosition", Some(json!(100 - p)))
                } else if p >= 50 {
                    self.action(id, "Open", None)
                } else {
                    self.action(id, "Close", None)
                }
            }
            ("cover", "cover.position", "stop") if d.has("Hold") => self.action(id, "Hold", None),
            ("power", "switch.relay", "set") if d.power() => {
                let on = on.ok_or_else(|| Error::Invalid("on is required".into()))?;
                self.action(id, if on { "TurnOn" } else { "TurnOff" }, None)
            }
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let (status, v) = host::get_json(&format!("http://{host_}/v2/sys/version"), 2_000).ok()?;
        let id = v["bondid"].as_str().filter(|_| status == 200)?.to_string();
        let model = v["model"].as_str().map(|m| format!("Bond {m}")).unwrap_or_else(|| "Bond Bridge".into());
        Some(Found { model, device_id: Some(id), firmware: v["fw_ver"].as_str().map(str::to_string), ..Found::default() })
    }

    /// `link`: the Bridge gives its token in the 10 minutes after it is powered up.
    fn pair(step: &str, input: Value) -> Result<Paired> {
        if step != "link" {
            return Err(Error::Unsupported(format!("unknown step {step}")));
        }
        let host_ = input["host"].as_str().map(str::trim).filter(|h| valid_host(h)).ok_or_else(|| Error::Invalid("invalid address".into()))?;
        let (status, t) = host::get_json(&format!("http://{host_}/v2/token"), TIMEOUT_MS)?;
        let token = t["token"].as_str().filter(|tok| status == 200 && int(&t["locked"]) == Some(0) && !tok.is_empty());
        let Some(token) = token else {
            return Ok(Paired::Waiting(
                match input["lang"].as_str() {
                    Some("en") => "Unplug the Bond Bridge, plug it back in, then click « Add » within 10 minutes.",
                    Some("es") => "Desenchufe el Bond Bridge, vuelva a enchufarlo y haga clic en «Añadir» en 10 minutos.",
                    _ => "Débranchez le Bond Bridge, rebranchez-le, puis cliquez sur « Ajouter » dans les 10 minutes.",
                }
                .into(),
            ));
        };
        let me = Bond { host: host_.to_string(), token: token.to_string(), bond_id: None, devices: RefCell::default() };
        let v = me.version()?;
        let mut config = json!({"host": host_});
        if let Some(id) = v["bondid"].as_str() {
            config["device_id"] = json!(id);
        }
        let name = me.get("/v2/bridge").ok().and_then(|b| b["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).map(str::to_string)).unwrap_or_else(|| "Bond".into());
        Ok(Paired::Done(PairedSource { config: config.to_string(), secret: token.to_string(), name }))
    }
}

module!(Bond);
