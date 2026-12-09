//! WLED LED controllers (ESP8266, ESP32), on the local network: the JSON API (`/json/info`,
//! `/json/state`), no account and no password.
//!
//! - `light`: the whole strip (master on and brightness), with the color and the white of its main
//!   segment. With several segments, each one is a light of its own (`seg:N`).
//! - `effect`, `palette` and `preset`: what WLED plays, as choices (`generic.select`).
//!
//! The lists of effects, palettes and presets are asked once, then every ten minutes (presets).

use breezone_module_sdk::{device, host, json, module, Described, DeviceInfo, Driver, Error, Found, Result, State, Value};
use std::cell::RefCell;

#[cfg(test)]
mod tests;

const TIMEOUT_MS: u32 = 3000;
/// How long the presets are kept (s): they change only when saved on the controller.
const PRESETS_FOR: i64 = 600;

fn valid_host(host: &str) -> bool {
    !host.is_empty() && host.len() <= 253 && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'))
}

/// `a8032a1b2c3d` → `a8:03:2a:1b:2c:3d`.
fn mac_of(raw: &str) -> Option<String> {
    let hex: String = raw.chars().filter(char::is_ascii_hexdigit).collect::<String>().to_ascii_lowercase();
    (hex.len() == 12).then(|| hex.as_bytes().chunks(2).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join(":"))
}

/// What the strip can show (`info.leds.lc`): RGB, a white channel, a white temperature (CCT).
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Caps {
    rgb: bool,
    white: bool,
    cct: bool,
}

impl Caps {
    fn of(info: &Value) -> Caps {
        let leds = &info["leds"];
        match leds["lc"].as_u64() {
            Some(lc) => Caps { rgb: lc & 1 != 0, white: lc & 2 != 0, cct: lc & 4 != 0 },
            // Before 0.14: `rgbw` and `cct` booleans.
            None => Caps { rgb: true, white: leds["rgbw"].as_bool().unwrap_or(false), cct: leds["cct"].as_bool().unwrap_or(false) },
        }
    }
}

const CCT_MIN: i64 = 2700;
const CCT_MAX: i64 = 6500;

/// The lists asked once: effects and palettes (their order is their number), presets (by number).
#[derive(Default)]
struct Lists {
    effects: Vec<String>,
    palettes: Vec<String>,
    presets: Vec<(i64, String)>,
    presets_at: i64,
}

pub struct Wled {
    host: String,
    device_id: Option<String>,
    lists: RefCell<Lists>,
    caps: RefCell<Option<Caps>>,
}

fn pct(bri: i64) -> i64 {
    ((bri.clamp(0, 255) * 100 + 127) / 255).clamp(0, 100)
}

fn bri(pct: i64) -> i64 {
    ((pct.clamp(0, 100) * 255 + 50) / 100).clamp(1, 255)
}

fn hex_color(c: &Value) -> Option<String> {
    let c = c.as_array()?;
    let ch = |i: usize| c.get(i).and_then(Value::as_u64).unwrap_or(0).min(255);
    Some(format!("#{:02x}{:02x}{:02x}", ch(0), ch(1), ch(2)))
}

fn rgb_of(hex: &str) -> Option<[u8; 3]> {
    let h = hex.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

/// The white temperature of a segment: `cct` is 0–255 (warm to cold) or kelvins.
fn kelvin_of(cct: i64) -> i64 {
    if cct > 255 {
        cct.clamp(CCT_MIN, CCT_MAX)
    } else {
        CCT_MIN + (CCT_MAX - CCT_MIN) * cct.clamp(0, 255) / 255
    }
}

impl Wled {
    fn get(&self, path: &str) -> Result<Value> {
        let answer = host::request("GET", &format!("http://{}{path}", self.host), &[], None, TIMEOUT_MS)?;
        if answer.status >= 400 {
            return Err(Error::Unreachable(format!("{path}: {}", answer.status)));
        }
        breezone_module_sdk::serde_json::from_slice(&answer.body).map_err(|e| Error::Invalid(format!("{path}: {e}")))
    }

    fn post(&self, body: Value) -> Result<()> {
        let answer = host::request("POST", &format!("http://{}/json/state", self.host), &[("Content-Type", "application/json")], Some(body.to_string().as_bytes()), TIMEOUT_MS)?;
        if answer.status >= 400 {
            return Err(Error::Invalid(format!("WLED refused: {}", answer.status)));
        }
        Ok(())
    }

    fn caps(&self) -> Result<Caps> {
        if let Some(c) = *self.caps.borrow() {
            return Ok(c);
        }
        let c = Caps::of(&self.get("/json/info")?);
        *self.caps.borrow_mut() = Some(c);
        Ok(c)
    }

    fn effects_and_palettes(&self) -> Result<()> {
        if !self.lists.borrow().effects.is_empty() {
            return Ok(());
        }
        let names = |v: Value| v.as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or_default().to_string()).collect::<Vec<_>>()).unwrap_or_default();
        let effects = names(self.get("/json/eff")?);
        let palettes = names(self.get("/json/pal").unwrap_or(Value::Null));
        let mut l = self.lists.borrow_mut();
        l.effects = effects;
        l.palettes = palettes;
        Ok(())
    }

    fn presets(&self) {
        if self.lists.borrow().presets_at > 0 && self.lists.borrow().presets_at + PRESETS_FOR > host::now() {
            return;
        }
        let Ok(all) = self.get("/presets.json") else { return };
        let mut presets: Vec<(i64, String)> = all
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(id, p)| {
                let id = id.parse::<i64>().ok().filter(|i| *i > 0)?;
                let name = p["n"].as_str().filter(|n| !n.is_empty()).map(str::to_string).unwrap_or_else(|| format!("Préréglage {id}"));
                // A playlist is a preset too; an empty slot is not.
                p.as_object().filter(|o| !o.is_empty()).map(|_| (id, name))
            })
            .collect();
        presets.sort();
        let mut l = self.lists.borrow_mut();
        l.presets = presets;
        l.presets_at = host::now();
    }

    /// The segments in use: (id, segment).
    fn segments(state: &Value) -> Vec<(i64, Value)> {
        state["seg"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|s| s["stop"].as_i64().unwrap_or(1) > s["start"].as_i64().unwrap_or(0))
            .filter_map(|s| Some((s["id"].as_i64()?, s.clone())))
            .collect()
    }

    fn main_segment(state: &Value) -> i64 {
        state["mainseg"].as_i64().unwrap_or(0)
    }

    fn light_state(&self, on: bool, brightness: i64, seg: &Value, caps: Caps) -> State {
        let mut s = State::new();
        s.insert("on".into(), json!(on));
        s.insert("brightness".into(), json!(pct(brightness)));
        s.insert("reachable".into(), json!(true));
        let first = &seg["col"][0];
        let white = first.get(3).and_then(Value::as_i64).unwrap_or(0);
        let rgb_black = (0..3).all(|i| first.get(i).and_then(Value::as_i64).unwrap_or(0) == 0);
        if caps.rgb {
            if let Some(c) = hex_color(first) {
                s.insert("color".into(), json!(c));
            }
        }
        if caps.cct {
            s.insert("color_temp".into(), json!(kelvin_of(seg["cct"].as_i64().unwrap_or(127))));
            s.insert("color_temp_min".into(), json!(CCT_MIN));
            s.insert("color_temp_max".into(), json!(CCT_MAX));
        }
        if caps.rgb && (caps.white || caps.cct) {
            s.insert("mode".into(), json!(if rgb_black && white > 0 || !caps.rgb { "white" } else { "color" }));
        }
        s
    }

    /// What `set` of `light` asks of a segment (`seg`: `None` for the whole strip).
    fn light_body(&self, seg: Option<i64>, main: i64, params: &State, caps: Caps) -> Result<Value> {
        let mut top = serde_map();
        let mut segment = serde_map();
        let target = seg.unwrap_or(main);
        segment.insert("id".into(), json!(target));
        if let Some(on) = params.get("on").and_then(Value::as_bool) {
            if seg.is_some() {
                segment.insert("on".into(), json!(on));
            } else {
                top.insert("on".into(), json!(on));
            }
        }
        if let Some(b) = params.get("brightness").and_then(Value::as_i64) {
            let (key, map) = if seg.is_some() { ("bri", &mut segment) } else { ("bri", &mut top) };
            if b <= 0 {
                map.insert("on".into(), json!(false));
            } else {
                map.insert(key.into(), json!(bri(b)));
                map.insert("on".into(), json!(true));
            }
        }
        if let Some(hex) = params.get("color").and_then(Value::as_str) {
            let [r, g, b] = rgb_of(hex).ok_or_else(|| Error::Invalid(format!("color {hex}: #rrggbb expected")))?;
            let col = if caps.white { json!([[r, g, b, 0]]) } else { json!([[r, g, b]]) };
            segment.insert("col".into(), col);
            turn_on(&mut top, &mut segment, seg.is_some());
        }
        if let Some(k) = params.get("color_temp").and_then(Value::as_i64) {
            if caps.cct {
                segment.insert("cct".into(), json!(k.clamp(CCT_MIN, CCT_MAX)));
                if caps.rgb && caps.white {
                    segment.insert("col".into(), json!([[0, 0, 0, 255]]));
                }
            } else if caps.white {
                segment.insert("col".into(), json!([[0, 0, 0, 255]]));
            } else {
                return Err(Error::Unsupported("this strip has no white".into()));
            }
            turn_on(&mut top, &mut segment, seg.is_some());
        }
        if let Some(ms) = params.get("transition_ms").and_then(Value::as_i64) {
            top.insert("tt".into(), json!((ms / 100).clamp(0, 65535)));
        }
        if segment.len() > 1 {
            top.insert("seg".into(), json!([Value::Object(segment)]));
        }
        Ok(Value::Object(top))
    }
}

fn serde_map() -> breezone_module_sdk::Map<String, Value> {
    breezone_module_sdk::Map::new()
}

/// A color chosen turns the light on, as with the other lights of Breezone.
fn turn_on(top: &mut breezone_module_sdk::Map<String, Value>, segment: &mut breezone_module_sdk::Map<String, Value>, on_segment: bool) {
    if on_segment {
        segment.entry("on").or_insert(json!(true));
    }
    top.entry("on").or_insert(json!(true));
}

fn select_state(options: &[String], value: Option<&str>) -> State {
    let mut s = State::new();
    s.insert("options".into(), json!(options));
    if let Some(v) = value {
        s.insert("value".into(), json!(v));
    }
    s
}

impl Driver for Wled {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default().to_string();
        if !valid_host(&host_) {
            return Err(Error::Invalid("invalid WLED address".into()));
        }
        let device_id = config["device_id"].as_str().filter(|d| !d.is_empty()).map(str::to_string);
        Ok(Wled { host: host_, device_id, lists: RefCell::new(Lists::default()), caps: RefCell::new(None) })
    }

    fn describe(&self) -> Result<Described> {
        let info = self.get("/json/info")?;
        let mac = info["mac"].as_str().and_then(mac_of);
        if let (Some(expected), Some(mac)) = (&self.device_id, &mac) {
            if expected != mac {
                return Err(Error::Invalid(format!("another WLED answers at this address ({mac}): scan the network again")));
            }
        }
        let caps = Caps::of(&info);
        *self.caps.borrow_mut() = Some(caps);
        let state = self.get("/json/state")?;
        let name = info["name"].as_str().filter(|n| !n.is_empty()).unwrap_or("WLED").to_string();
        let mut devices: Vec<DeviceInfo> = vec![device("light", "light", &["light@1"], name.clone())];
        let segments = Wled::segments(&state);
        if segments.len() > 1 {
            for (id, seg) in &segments {
                let label = seg["n"].as_str().filter(|n| !n.is_empty()).map(str::to_string).unwrap_or_else(|| format!("{name} · segment {}", id + 1));
                devices.push(device(format!("seg:{id}"), "light", &["light@1"], label));
            }
        }
        devices.push(device("effect", "generic.select", &["generic.select@1"], format!("{name} · effet")));
        devices.push(device("palette", "generic.select", &["generic.select@1"], format!("{name} · palette")));
        self.presets();
        if !self.lists.borrow().presets.is_empty() {
            devices.push(device("preset", "generic.select", &["generic.select@1"], format!("{name} · préréglage")));
        }
        let product = info["product"].as_str().filter(|p| !p.is_empty() && *p != "FOSS").map(|p| format!("WLED {p}")).unwrap_or_else(|| "WLED".into());
        Ok(Described { model: product, firmware: info["ver"].as_str().map(str::to_string), devices, identity: mac })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let caps = self.caps()?;
        let state = self.get("/json/state")?;
        self.effects_and_palettes()?;
        self.presets();
        let on = state["on"].as_bool().unwrap_or(false);
        let main = Wled::main_segment(&state);
        let segments = Wled::segments(&state);
        let main_seg = segments.iter().find(|(id, _)| *id == main).map(|(_, s)| s.clone()).unwrap_or(Value::Null);
        let mut out = vec![("light".to_string(), self.light_state(on, state["bri"].as_i64().unwrap_or(0), &main_seg, caps))];
        if segments.len() > 1 {
            for (id, seg) in &segments {
                out.push((format!("seg:{id}"), self.light_state(on && seg["on"].as_bool().unwrap_or(true), seg["bri"].as_i64().unwrap_or(255), seg, caps)));
            }
        }
        let lists = self.lists.borrow();
        let name_at = |list: &[String], i: Option<i64>| i.and_then(|i| usize::try_from(i).ok()).and_then(|i| list.get(i)).cloned();
        out.push(("effect".into(), select_state(&lists.effects, name_at(&lists.effects, main_seg["fx"].as_i64()).as_deref())));
        out.push(("palette".into(), select_state(&lists.palettes, name_at(&lists.palettes, main_seg["pal"].as_i64()).as_deref())));
        if !lists.presets.is_empty() {
            let names: Vec<String> = lists.presets.iter().map(|(_, n)| n.clone()).collect();
            let current = state["ps"].as_i64().and_then(|ps| lists.presets.iter().find(|(id, _)| *id == ps)).map(|(_, n)| n.as_str());
            out.push(("preset".into(), select_state(&names, current)));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        match (trait_name, action) {
            ("light", "set") => {
                let caps = self.caps()?;
                let seg = match reference {
                    "light" => None,
                    r => Some(r.strip_prefix("seg:").and_then(|n| n.parse::<i64>().ok()).ok_or_else(|| Error::Invalid(format!("unknown light {r}")))?),
                };
                let main = Wled::main_segment(&self.get("/json/state")?);
                self.post(self.light_body(seg, main, params, caps)?)
            }
            ("generic.select", "set") => {
                let wanted = params.get("value").and_then(Value::as_str).ok_or_else(|| Error::Invalid("`value` is required".into()))?;
                self.effects_and_palettes()?;
                let index = |list: &[String]| list.iter().position(|n| n == wanted).ok_or_else(|| Error::Invalid(format!("unknown choice {wanted}")));
                let body = match reference {
                    "effect" => json!({"on": true, "seg": [{"id": Wled::main_segment(&self.get("/json/state")?), "fx": index(&self.lists.borrow().effects)?}]}),
                    "palette" => json!({"seg": [{"id": Wled::main_segment(&self.get("/json/state")?), "pal": index(&self.lists.borrow().palettes)?}]}),
                    "preset" => {
                        self.presets();
                        let id =
                            self.lists.borrow().presets.iter().find(|(_, n)| n == wanted).map(|(id, _)| *id).ok_or_else(|| Error::Invalid(format!("unknown preset {wanted}")))?;
                        json!({"ps": id})
                    }
                    r => return Err(Error::Invalid(format!("unknown choice {r}"))),
                };
                self.post(body)
            }
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    fn diagnostic(&self) -> Result<Value> {
        let info = self.get("/json/info")?;
        let lists = self.lists.borrow();
        Ok(json!({
            "ver": info["ver"], "arch": info["arch"], "leds": info["leds"], "wifi": info["wifi"],
            "effects": lists.effects.len(), "palettes": lists.palettes.len(), "presets": lists.presets.len()
        }))
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let answer = host::request("GET", &format!("http://{host_}/json/info"), &[], None, 2000).ok()?;
        let info: Value = breezone_module_sdk::serde_json::from_slice(&answer.body).ok()?;
        if info["brand"].as_str().is_some_and(|b| b != "WLED") || info["leds"].is_null() || info["ver"].is_null() {
            return None;
        }
        let mac = info["mac"].as_str().and_then(mac_of);
        Some(Found {
            model: info["name"].as_str().filter(|n| !n.is_empty()).map(|n| format!("WLED « {n} »")).unwrap_or_else(|| "WLED".into()),
            device_id: mac.clone(),
            mac,
            firmware: info["ver"].as_str().map(str::to_string),
            ..Found::default()
        })
    }

    fn probe(host_: &str) -> Option<String> {
        Self::identify(host_, None).map(|f| f.model)
    }
}

module!(Wled);
