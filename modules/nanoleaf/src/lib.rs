//! Nanoleaf light panels (Shapes, Canvas, Elements, Lines, Light Panels), on the local network:
//! their OpenAPI (port 16021), as Home Assistant uses it. Paired by holding the power button of
//! the controller (a token from `/api/v1/new`); on, brightness, white, colour and the effects
//! saved in the Nanoleaf app.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Map, Paired, PairedSource, Result, State, Value};
use std::cell::RefCell;

const PORT: u16 = 16021;
const TIMEOUT_MS: u32 = 5_000;

pub struct Nanoleaf {
    host: String,
    token: String,
    /// The serial number the pairing found: another controller at the address is not this one.
    serial: Option<String>,
    last: RefCell<Option<Value>>,
}

fn valid_host(h: &str) -> bool {
    !h.is_empty() && h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
}

/// A hue (0–360) and saturation (0–100) as "#rrggbb", at full brightness.
pub fn hex_of(h: f64, s: f64) -> String {
    let c = s / 100.0;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let (r, g, b) = match (h.rem_euclid(360.0) / 60.0) as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = 1.0 - c;
    let to = |f: f64| ((f + m) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", to(r), to(g), to(b))
}

/// "#rrggbb" as a hue (0–360) and saturation (0–100).
pub fn hue_of(hex: &str) -> Option<(i64, i64)> {
    let h = hex.trim_start_matches('#');
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok().map(|v| v as f64 / 255.0);
    let (r, g, b) = (p(0)?, p(2)?, p(4)?);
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
    Some((hue.round() as i64 % 360, if max == 0.0 { 0 } else { (d / max * 100.0).round() as i64 }))
}

/// The effects that are a state, not an effect chosen.
fn chosen(effect: &str) -> bool {
    !effect.is_empty() && !(effect.starts_with('*') && effect.ends_with('*'))
}

impl Nanoleaf {
    fn url(&self, path: &str) -> String {
        format!("http://{}:{PORT}/api/v1/{}/{path}", self.host, self.token)
    }

    fn refused(&self, status: u16) -> Error {
        match status {
            401 | 403 => Error::Invalid("Nanoleaf refuses the token: pair the controller again".into()),
            s => Error::Unreachable(format!("Nanoleaf {}: HTTP {s}", self.host)),
        }
    }

    fn all(&self) -> Result<Value> {
        let a = host::request("GET", &self.url(""), &[], None, TIMEOUT_MS)?;
        if a.status != 200 {
            return Err(self.refused(a.status));
        }
        let v = a.json()?;
        if let (Some(want), Some(got)) = (&self.serial, v["serialNo"].as_str()) {
            if want != got {
                return Err(Error::Unreachable(format!("another Nanoleaf answers at {} ({got})", self.host)));
            }
        }
        *self.last.borrow_mut() = Some(v.clone());
        Ok(v)
    }

    fn put(&self, path: &str, body: Value) -> Result<()> {
        let body = body.to_string();
        let a = host::request("PUT", &self.url(path), &[("Content-Type", "application/json")], Some(body.as_bytes()), TIMEOUT_MS)?;
        if !(200..300).contains(&a.status) {
            return Err(self.refused(a.status));
        }
        Ok(())
    }

    fn effects(&self) -> Result<Vec<String>> {
        let v = match self.last.borrow().clone() {
            Some(v) => v,
            None => self.all()?,
        };
        Ok(v["effects"]["effectsList"].as_array().into_iter().flatten().filter_map(|e| e.as_str()).map(str::to_string).collect())
    }
}

impl Driver for Nanoleaf {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default().to_string();
        if !valid_host(&host_) {
            return Err(Error::Invalid("invalid Nanoleaf address".into()));
        }
        let token = secret.as_ref().and_then(Value::as_str).unwrap_or_default().to_string();
        if token.is_empty() || !token.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(Error::Invalid("the Nanoleaf controller is not paired".into()));
        }
        Ok(Nanoleaf { host: host_, token, serial: config["device_id"].as_str().map(str::to_string), last: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let v = self.all()?;
        let name = v["name"].as_str().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("Nanoleaf").to_string();
        let model = v["model"].as_str().map(|m| format!("Nanoleaf {m}")).unwrap_or_else(|| "Nanoleaf".into());
        Ok(Described {
            model,
            firmware: v["firmwareVersion"].as_str().map(str::to_string),
            identity: v["serialNo"].as_str().map(|s| format!("nanoleaf-{}", s.to_lowercase())),
            devices: vec![device("light", "light", &["light@1"], name.clone()), device("effect", "select", &["generic.select@1"], format!("{name} effet"))],
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let v = self.all()?;
        let s = &v["state"];
        let mut light = State::new();
        light.insert("on".into(), json!(s["on"]["value"].as_bool().unwrap_or(false)));
        let (bmax, b) = (s["brightness"]["max"].as_f64().unwrap_or(100.0).max(1.0), s["brightness"]["value"].as_f64().unwrap_or_default());
        light.insert("brightness".into(), json!((b * 100.0 / bmax).round() as i64));
        if let (Some(lo), Some(hi)) = (s["ct"]["min"].as_i64(), s["ct"]["max"].as_i64()) {
            light.insert("color_temp_min".into(), json!(lo));
            light.insert("color_temp_max".into(), json!(hi));
        }
        match s["colorMode"].as_str() {
            Some("hs") => {
                light.insert("mode".into(), json!("color"));
                light.insert("color".into(), json!(hex_of(s["hue"]["value"].as_f64().unwrap_or_default(), s["sat"]["value"].as_f64().unwrap_or_default())));
            }
            Some("ct") => {
                light.insert("mode".into(), json!("white"));
                light.insert("color_temp".into(), json!(s["ct"]["value"].as_i64().unwrap_or(4000)));
            }
            _ => {}
        }
        let list = self.effects()?;
        let current = v["effects"]["select"].as_str().filter(|e| chosen(e) && list.iter().any(|l| l == e)).unwrap_or_default();
        let mut effect = State::new();
        effect.insert("value".into(), json!(current));
        effect.insert("options".into(), json!(list));
        Ok(vec![("light".into(), light), ("effect".into(), effect)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        match (reference, action) {
            ("light", "set") => {
                let mut body = Map::new();
                let fade = params.get("transition_ms").and_then(Value::as_u64).map(|ms| (ms / 1000).min(60));
                if let Some(b) = params.get("brightness").and_then(Value::as_i64) {
                    let mut v = json!({"value": b.clamp(1, 100)});
                    if let Some(d) = fade {
                        v["duration"] = json!(d);
                    }
                    body.insert("brightness".into(), v);
                }
                if let Some(k) = params.get("color_temp").and_then(Value::as_i64) {
                    body.insert("ct".into(), json!({"value": k}));
                }
                if let Some(hex) = params.get("color").and_then(Value::as_str) {
                    let (h, s) = hue_of(hex).ok_or_else(|| Error::Invalid(format!("not a colour: {hex}")))?;
                    body.insert("hue".into(), json!({"value": h}));
                    body.insert("sat".into(), json!({"value": s}));
                }
                if let Some(on) = params.get("on").and_then(Value::as_bool) {
                    body.insert("on".into(), json!({"value": on}));
                }
                if body.is_empty() {
                    return Err(Error::Invalid("nothing to set".into()));
                }
                self.put("state", Value::Object(body))?;
            }
            ("effect", "set") => {
                let name = params.get("value").and_then(Value::as_str).ok_or_else(|| Error::Invalid("value is needed".into()))?;
                if !self.effects()?.iter().any(|e| e == name) {
                    return Err(Error::Invalid(format!("no effect named {name}")));
                }
                self.put("effects", json!({"select": name}))?;
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        let txt = announced.map(|a| &a["txt"]).filter(|t| t.is_object());
        if txt.is_none() {
            // Found by its port: without a token, a Nanoleaf answers 401 at the root of its API.
            let a = host::request("GET", &format!("http://{host_}:{PORT}/api/v1/"), &[], None, 2_000).ok()?;
            if a.status != 401 {
                return None;
            }
        }
        let id = txt.and_then(|t| t["id"].as_str()).map(str::to_lowercase);
        let model = txt.and_then(|t| t["md"].as_str()).map(|m| format!("Nanoleaf {m}")).unwrap_or_else(|| "Nanoleaf".into());
        let firmware = txt.and_then(|t| t["srcvers"].as_str()).map(str::to_string);
        Some(Found { model, mac: id, firmware, note: Some("appairage : maintenir le bouton marche du contrôleur 5 à 7 s".into()), ..Found::default() })
    }

    /// `link`: the controller gives a token in the 30 seconds after its power button is held.
    fn pair(step: &str, input: Value) -> Result<Paired> {
        if step != "link" {
            return Err(Error::Unsupported(format!("unknown step {step}")));
        }
        let host_ = input["host"].as_str().map(str::trim).filter(|h| valid_host(h)).ok_or_else(|| Error::Invalid("invalid address".into()))?;
        let a = host::request("POST", &format!("http://{host_}:{PORT}/api/v1/new"), &[], None, TIMEOUT_MS)?;
        match a.status {
            200 => {
                let token = a.json()?["auth_token"].as_str().map(str::to_string).ok_or_else(|| Error::Unreachable("Nanoleaf: no token".into()))?;
                let me = Nanoleaf { host: host_.to_string(), token: token.clone(), serial: None, last: RefCell::default() };
                let v = me.all()?;
                let mut config = json!({"host": host_});
                if let Some(serial) = v["serialNo"].as_str() {
                    config["device_id"] = json!(serial);
                }
                let name = v["name"].as_str().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("Nanoleaf").to_string();
                Ok(Paired::Done(PairedSource { config: config.to_string(), secret: token, name }))
            }
            403 => Ok(Paired::Waiting(
                match input["lang"].as_str() {
                    Some("en") => "Hold the power button of the Nanoleaf controller for 5 to 7 seconds, until its lights flash, then click « Add » within 30 seconds.",
                    Some("es") => "Mantenga pulsado el botón de encendido del controlador Nanoleaf de 5 a 7 segundos, hasta que parpadeen sus luces, y haga clic en «Añadir» en 30 segundos.",
                    _ => "Maintenez le bouton marche du contrôleur Nanoleaf 5 à 7 secondes, jusqu'à ce que ses voyants clignotent, puis cliquez sur « Ajouter » dans les 30 secondes.",
                }
                .into(),
            )),
            s => Err(Error::Unreachable(format!("Nanoleaf {host_}: HTTP {s}"))),
        }
    }
}

module!(Nanoleaf);
