//! Twinkly lights (strings, curtains, Flex, Squares…), on the local network: their `xled` API, as
//! `ttls` (Home Assistant) uses it. A token from a challenge (`login`, then `verify`), kept until
//! it expires; on, brightness, one colour, and the effects saved in the Twinkly app (movies).

#[cfg(test)]
mod tests;

use base64::Engine;
use breezone_module_sdk::{device, host, module, serde_json, Described, Driver, Error, Found, Result, State, Value};
use serde_json::json;
use std::cell::RefCell;

const TIMEOUT_MS: u32 = 5_000;
const OK: i64 = 1000;

#[derive(Clone, Debug)]
struct Details {
    name: String,
    mac: String,
    product: String,
    firmware: Option<String>,
}

pub struct Twinkly {
    host: String,
    /// The token and when it ends.
    token: RefCell<Option<(String, i64)>>,
    details: RefCell<Option<Details>>,
}

/// "#rrggbb" as red, green and blue.
pub fn rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let h = hex.trim_start_matches('#');
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some((p(0)?, p(2)?, p(4)?))
}

impl Twinkly {
    fn url(&self, path: &str) -> String {
        format!("http://{}/xled/v1/{path}", self.host)
    }

    fn checked(&self, status: u16, v: Value) -> Result<Value> {
        if status != 200 {
            return Err(Error::Unreachable(format!("Twinkly {}: HTTP {status}", self.host)));
        }
        match v["code"].as_i64() {
            Some(OK) => Ok(v),
            code => Err(Error::Unreachable(format!("Twinkly {}: code {}", self.host, code.unwrap_or_default()))),
        }
    }

    fn login(&self) -> Result<String> {
        let mut challenge = [0u8; 32];
        getrandom::fill(&mut challenge).map_err(|e| Error::Unreachable(e.to_string()))?;
        let body = json!({"challenge": base64::engine::general_purpose::STANDARD.encode(challenge)}).to_string();
        let a = host::request("POST", &self.url("login"), &[("Content-Type", "application/json")], Some(body.as_bytes()), TIMEOUT_MS)?;
        let v = self.checked(a.status, a.json()?)?;
        let token = v["authentication_token"].as_str().ok_or_else(|| Error::Unreachable("Twinkly: no token".into()))?.to_string();
        let lasts = v["authentication_token_expires_in"].as_i64().unwrap_or(14_400);
        let headers = [("Content-Type", "application/json"), ("X-Auth-Token", token.as_str())];
        let a = host::request("POST", &self.url("verify"), &headers, Some(b"{}"), TIMEOUT_MS)?;
        self.checked(a.status, a.json()?)?;
        // A minute early, so as not to ask with a token that ends on the way.
        *self.token.borrow_mut() = Some((token.clone(), host::now() + lasts - 60));
        Ok(token)
    }

    fn token(&self) -> Result<String> {
        let kept = self.token.borrow().clone();
        match kept {
            Some((t, until)) if until > host::now() => Ok(t),
            _ => self.login(),
        }
    }

    /// A request with the token, logging in again once if it was refused.
    fn call(&self, method: &str, path: &str, body: Option<Value>) -> Result<Value> {
        for again in [false, true] {
            let token = self.token()?;
            let headers = [("Content-Type", "application/json"), ("X-Auth-Token", token.as_str())];
            let body = body.as_ref().map(|b| b.to_string());
            let a = host::request(method, &self.url(path), &headers, body.as_deref().map(str::as_bytes), TIMEOUT_MS)?;
            if a.status == 401 && !again {
                *self.token.borrow_mut() = None;
                continue;
            }
            return self.checked(a.status, a.json()?);
        }
        unreachable!()
    }

    fn details(&self) -> Result<Details> {
        if let Some(d) = self.details.borrow().clone() {
            return Ok(d);
        }
        let a = host::request("GET", &self.url("gestalt"), &[], None, TIMEOUT_MS)?;
        let g = self.checked(a.status, a.json()?)?;
        let d = Details {
            name: g["device_name"].as_str().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("Twinkly").to_string(),
            mac: g["mac"].as_str().unwrap_or_default().to_lowercase(),
            product: g["product_code"].as_str().unwrap_or_default().to_string(),
            firmware: g["firmware_version"].as_str().map(str::to_string),
        };
        *self.details.borrow_mut() = Some(d.clone());
        Ok(d)
    }

    fn movies(&self) -> Result<Vec<(i64, String)>> {
        let v = self.call("GET", "movies", None)?;
        Ok(v["movies"].as_array().into_iter().flatten().filter_map(|m| Some((m["id"].as_i64()?, m["name"].as_str()?.trim().to_string()))).collect())
    }

    fn set_mode(&self, mode: &str) -> Result<()> {
        self.call("POST", "led/mode", Some(json!({"mode": mode}))).map(|_| ())
    }
}

impl Driver for Twinkly {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default().to_string();
        if host_.is_empty() || !host_.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':')) {
            return Err(Error::Invalid("invalid Twinkly address".into()));
        }
        Ok(Twinkly { host: host_, token: RefCell::default(), details: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let d = self.details()?;
        let model = if d.product.is_empty() { "Twinkly".to_string() } else { format!("Twinkly {}", d.product) };
        Ok(Described {
            model,
            firmware: d.firmware.clone(),
            identity: (!d.mac.is_empty()).then(|| format!("twinkly-{}", d.mac.replace(':', ""))),
            devices: vec![device("light", "light", &["light@1"], d.name.clone()), device("effect", "select", &["generic.select@1"], format!("{} effet", d.name))],
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mode = self.call("GET", "led/mode", None)?;
        let mode = mode["mode"].as_str().unwrap_or("off").to_string();
        let brightness = self.call("GET", "led/out/brightness", None)?;
        let level = if brightness["mode"] == "disabled" { 100 } else { brightness["value"].as_i64().unwrap_or(100) };
        let mut light = State::new();
        light.insert("on".into(), json!(mode != "off"));
        light.insert("brightness".into(), json!(level.clamp(0, 100)));
        if mode == "color" {
            if let Ok(c) = self.call("GET", "led/color", None) {
                let part = |k: &str| c[k].as_u64().unwrap_or_default().min(255);
                light.insert("color".into(), json!(format!("#{:02x}{:02x}{:02x}", part("red"), part("green"), part("blue"))));
                light.insert("mode".into(), json!("color"));
            }
        }
        let movies = self.movies().unwrap_or_default();
        let current = if mode == "movie" { self.call("GET", "movies/current", None).ok().and_then(|c| c["name"].as_str().map(|s| s.trim().to_string())) } else { None };
        let mut effect = State::new();
        effect.insert("value".into(), json!(current.filter(|c| movies.iter().any(|(_, n)| n == c)).unwrap_or_default()));
        effect.insert("options".into(), json!(movies.iter().map(|(_, n)| n.clone()).collect::<Vec<_>>()));
        Ok(vec![("light".into(), light), ("effect".into(), effect)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        match (reference, action) {
            ("light", "set") => {
                if let Some(b) = params.get("brightness").and_then(Value::as_i64) {
                    self.call("POST", "led/out/brightness", Some(json!({"mode": "enabled", "type": "A", "value": b.clamp(1, 100)})))?;
                }
                let colour = params.get("color").and_then(Value::as_str);
                if let Some(hex) = colour {
                    let (r, g, b) = rgb(hex).ok_or_else(|| Error::Invalid(format!("not a colour: {hex}")))?;
                    self.call("POST", "led/color", Some(json!({"red": r, "green": g, "blue": b})))?;
                    self.set_mode("color")?;
                }
                match params.get("on").and_then(Value::as_bool) {
                    Some(false) => self.set_mode("off")?,
                    // On as it was in the app: the effect saved, else one colour.
                    Some(true) if colour.is_none() => self.set_mode(if self.movies().map(|m| m.is_empty()).unwrap_or(true) { "color" } else { "movie" })?,
                    _ => {}
                }
            }
            ("effect", "set") => {
                let name = params.get("value").and_then(Value::as_str).ok_or_else(|| Error::Invalid("value is needed".into()))?;
                let id = self.movies()?.into_iter().find(|(_, n)| n == name).map(|(id, _)| id).ok_or_else(|| Error::Invalid(format!("no effect named {name}")))?;
                self.call("POST", "movies/current", Some(json!({"id": id})))?;
                self.set_mode("movie")?;
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let (_, g) = host::get_json(&format!("http://{host_}/xled/v1/gestalt"), 2_000).ok()?;
        if g["code"].as_i64() != Some(OK) {
            return None;
        }
        let mac = g["mac"].as_str().map(str::to_lowercase);
        let model = g["product_code"].as_str().map(|p| format!("Twinkly {p}")).unwrap_or_else(|| "Twinkly".into());
        Some(Found { model, device_id: mac.clone(), mac, firmware: g["firmware_version"].as_str().map(str::to_string), ..Found::default() })
    }
}

module!(Twinkly);
