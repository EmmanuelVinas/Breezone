//! FRITZ!Box: the devices of its Smart Home (FRITZ!DECT plugs and switches with their power,
//! thermostats, blinds, bulbs, door and window contacts, temperature and humidity sensors), through
//! its local AHA interface, with a user of the box that has the Smart Home right.
//!
//!   GET {box}/login_sid.lua?version=2                       → <SessionInfo> SID, Challenge, BlockTime
//!   GET {box}/login_sid.lua?version=2&username&response     → a SID (not 0000000000000000)
//!   GET {box}/webservices/homeautoswitch.lua?switchcmd&sid[&ain][&param…]
//!       getdevicelistinfos → <devicelist><device identifier functionbitmask…>…</device></devicelist>
//!       setswitchon/off, setsimpleonoff, sethkrtsoll, setlevelpercentage, setblind,
//!       setcolortemperature, setcolor, setunmappedcolor, getcolordefaults
//!   a SID that expired (20 minutes unused) → 403, logged in again.
//!
//! Found by the network search from the description of the box (TR-064, port 49000), which says
//! whether it has a Smart Home.

pub mod login;
pub mod map;

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Found, Result, State, Value};
use login::{SessionInfo, NO_SID};
use map::{Dev, Role};
use std::cell::RefCell;
use std::collections::HashMap;

/// Seconds a request may take (a box answers slowly while it sends to a DECT device).
const TIMEOUT_MS: u32 = 15_000;

pub struct Fritz {
    base: String,
    user: Option<String>,
    password: String,
    sid: RefCell<Option<String>>,
    /// The last devices read.
    devices: RefCell<Vec<Dev>>,
    /// The colours each bulb that is not `fullcolorsupport` takes.
    colors: RefCell<HashMap<String, Vec<(i64, i64)>>>,
}

/// A value put in an address.
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn base_of(host: &str) -> String {
    let h = host.trim().trim_end_matches('/');
    if h.starts_with("http://") || h.starts_with("https://") {
        h.to_string()
    } else {
        format!("http://{h}")
    }
}

impl Fritz {
    fn get(&self, path: &str) -> Result<host::Answer> {
        host::request("GET", &format!("{}{path}", self.base), &[], None, TIMEOUT_MS)
    }

    fn session_info(&self, query: &str) -> Result<SessionInfo> {
        let a = self.get(&format!("/login_sid.lua?version=2{query}"))?;
        if !(200..300).contains(&a.status) {
            return Err(Error::Unreachable(format!("the FRITZ!Box answers {} to the login", a.status)));
        }
        SessionInfo::parse(&String::from_utf8_lossy(&a.body)).ok_or_else(|| Error::Unreachable("this is not the login page of a FRITZ!Box".into()))
    }

    /// A new session: the challenge, then the answer made with the password.
    fn login(&self) -> Result<String> {
        let info = self.session_info("")?;
        if info.block_time > 0 {
            return Err(Error::Unreachable(format!("the FRITZ!Box refuses logins for {} s after wrong passwords", info.block_time)));
        }
        let user = self.user.clone().or_else(|| info.last_user().map(str::to_string)).unwrap_or_default();
        let answer = login::response(&info.challenge, &self.password).ok_or_else(|| Error::Unreachable(format!("unknown login challenge `{}`", info.challenge)))?;
        let done = self.session_info(&format!("&username={}&response={}", encode(&user), encode(&answer)))?;
        if done.sid.is_empty() || done.sid == NO_SID {
            return Err(Error::Invalid(format!("the FRITZ!Box refuses the user `{user}` or its password")));
        }
        if !done.smart_home() {
            return Err(Error::Invalid(format!("the user `{user}` does not have the Smart Home right on the FRITZ!Box")));
        }
        self.sid.replace(Some(done.sid.clone()));
        Ok(done.sid)
    }

    /// An AHA command, logged in again once when the session has expired.
    fn aha(&self, cmd: &str, ain: Option<&str>, params: &[(&str, String)]) -> Result<String> {
        for attempt in 0..2 {
            let kept = self.sid.borrow().clone();
            let sid = match kept {
                Some(s) => s,
                None => self.login()?,
            };
            let mut path = format!("/webservices/homeautoswitch.lua?switchcmd={cmd}&sid={sid}");
            if let Some(ain) = ain {
                path.push_str(&format!("&ain={}", encode(ain)));
            }
            for (k, v) in params {
                path.push_str(&format!("&{k}={}", encode(v)));
            }
            let a = self.get(&path)?;
            match a.status {
                200..=299 => {
                    let text = String::from_utf8_lossy(&a.body).trim().to_string();
                    if text == "inval" {
                        return Err(Error::Invalid(format!("the FRITZ!Box refuses {cmd}")));
                    }
                    return Ok(text);
                }
                403 if attempt == 0 => {
                    self.sid.replace(None);
                }
                s => return Err(Error::Unreachable(format!("the FRITZ!Box answers {s} to {cmd}"))),
            }
        }
        Err(Error::Unreachable("the FRITZ!Box does not keep the session".into()))
    }

    fn load(&self) -> Result<Vec<Dev>> {
        let xml = self.aha("getdevicelistinfos", None, &[])?;
        let list = map::devices(&xml).ok_or_else(|| Error::Unreachable("the FRITZ!Box gives no device list".into()))?;
        self.devices.replace(list.clone());
        Ok(list)
    }

    fn known(&self, ain: &str) -> Result<Dev> {
        if self.devices.borrow().is_empty() {
            self.load()?;
        }
        self.devices.borrow().iter().find(|d| d.ain == ain).cloned().ok_or_else(|| Error::Unsupported(format!("{ain}: unknown device")))
    }

    /// The colours a bulb takes, asked once.
    fn color_choices(&self, ain: &str) -> Result<Vec<(i64, i64)>> {
        if let Some(c) = self.colors.borrow().get(ain) {
            return Ok(c.clone());
        }
        let c = map::color_defaults(&self.aha("getcolordefaults", Some(ain), &[])?);
        self.colors.borrow_mut().insert(ain.to_string(), c.clone());
        Ok(c)
    }

    fn set_light(&self, d: &Dev, params: &State) -> Result<()> {
        let mut changed = false;
        if let Some(b) = params.get("brightness").and_then(Value::as_i64) {
            self.aha("setlevelpercentage", Some(&d.ain), &[("level", b.clamp(0, 100).to_string())])?;
            changed = true;
        }
        if let Some(k) = params.get("color_temp").and_then(Value::as_i64) {
            let t = map::COLOR_TEMPS.iter().copied().min_by_key(|t| (t - k).abs()).unwrap_or(k);
            self.aha("setcolortemperature", Some(&d.ain), &[("temperature", t.to_string()), ("duration", "0".into())])?;
            changed = true;
        }
        if let Some(hex) = params.get("color").and_then(Value::as_str) {
            let (hue, sat) = map::hex_hs(hex).ok_or_else(|| Error::Invalid(format!("`{hex}`: #rrggbb expected")))?;
            if d.full_color {
                self.aha("setunmappedcolor", Some(&d.ain), &[("hue", hue.to_string()), ("saturation", sat.to_string()), ("duration", "0".into())])?;
            } else {
                let (h, s) = map::nearest(&self.color_choices(&d.ain)?, hue, sat).ok_or_else(|| Error::Unsupported("this bulb gives no colour".into()))?;
                self.aha("setcolor", Some(&d.ain), &[("hue", h.to_string()), ("saturation", s.to_string()), ("duration", "0".into())])?;
            }
            changed = true;
        }
        match params.get("on").and_then(Value::as_bool) {
            Some(on) => {
                self.aha("setsimpleonoff", Some(&d.ain), &[("onoff", if on { "1" } else { "0" }.into())])?;
            }
            None if !changed => return Err(Error::Invalid("nothing to set".into())),
            None => {}
        }
        Ok(())
    }

    fn set_thermostat(&self, d: &Dev, params: &State) -> Result<()> {
        let off = params.get("on").and_then(Value::as_bool) == Some(false) || params.get("mode").and_then(Value::as_str) == Some("stop");
        let tsoll = if off {
            map::HKR_OFF
        } else if let Some(sp) = params.get("setpoint").and_then(Value::as_f64) {
            ((sp * 2.0).round() as i64).clamp(map::HKR_MIN, map::HKR_MAX)
        } else if params.get("on").and_then(Value::as_bool) == Some(true) || params.get("mode").and_then(Value::as_str) == Some("heating") {
            // On again: at its comfort temperature.
            d.hkr.and_then(|(_, _, komfort)| komfort).filter(|k| (map::HKR_MIN..=map::HKR_MAX).contains(k)).unwrap_or(42)
        } else {
            return Err(Error::Invalid("nothing to set".into()));
        };
        self.aha("sethkrtsoll", Some(&d.ain), &[("param", tsoll.to_string())]).map(|_| ())
    }
}

impl Driver for Fritz {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let text = |v: &Value, k: &str| v[k].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let host = text(&config, "host").ok_or_else(|| Error::Invalid("the address of the FRITZ!Box is required".into()))?;
        let password =
            secret.as_ref().and_then(|s| s["password"].as_str()).filter(|p| !p.is_empty()).ok_or_else(|| Error::Invalid("the password of the FRITZ!Box is required".into()))?;
        Ok(Fritz {
            base: base_of(&host),
            user: text(&config, "username"),
            password: password.to_string(),
            sid: RefCell::default(),
            devices: RefCell::default(),
            colors: RefCell::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        let list = self.load()?;
        Ok(Described { model: "FRITZ!Box".into(), firmware: None, devices: list.iter().filter_map(Dev::info).collect(), identity: None })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(self.load()?.iter().filter_map(|d| Some((d.ain.clone(), d.state()?))).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let d = self.known(reference)?;
        match (d.role(), trait_name, action) {
            (Some(Role::Switch), "switch.relay", "set") => {
                let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("`on` expected".into()))?;
                self.aha(if on { "setswitchon" } else { "setswitchoff" }, Some(&d.ain), &[]).map(|_| ())
            }
            (Some(Role::Light), "light", "set") => self.set_light(&d, params),
            (Some(Role::Thermostat), "climate.zone", "set") => self.set_thermostat(&d, params),
            (Some(Role::Blind), "cover.position", "set") => {
                let p = params.get("position").and_then(Value::as_i64).ok_or_else(|| Error::Invalid("`position` expected".into()))?.clamp(0, 100);
                match p {
                    100 => self.aha("setblind", Some(&d.ain), &[("target", "open".into())]),
                    0 => self.aha("setblind", Some(&d.ain), &[("target", "close".into())]),
                    p => self.aha("setlevelpercentage", Some(&d.ain), &[("level", (100 - p).to_string())]),
                }
                .map(|_| ())
            }
            (Some(Role::Blind), "cover.position", "stop") => self.aha("setblind", Some(&d.ain), &[("target", "stop".into())]).map(|_| ()),
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    /// Each device the box knows, with what it can do: the products left out show here.
    fn diagnostic(&self) -> Result<Value> {
        let list = self.load()?;
        Ok(json!({
            "devices": list.iter().map(|d| json!({
                "product": d.product,
                "firmware": d.firmware,
                "functionbitmask": d.bits,
                "present": d.present,
                "shown_as": d.role().map(|r| format!("{r:?}")),
            })).collect::<Vec<_>>(),
        }))
    }

    /// A FRITZ!Box with a Smart Home, from its description (TR-064).
    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let h = host_.split(':').next().unwrap_or(host_);
        let a = host::request("GET", &format!("http://{h}:49000/tr64desc.xml"), &[], None, 5_000).ok()?;
        let xml = String::from_utf8_lossy(&a.body).to_string();
        if !(200..300).contains(&a.status) || !xml.contains("X_AVM-DE_Homeauto") {
            return None;
        }
        let doc = roxmltree::Document::parse(&xml).ok()?;
        let first = |tag: &str| doc.descendants().find(|n| n.has_tag_name(tag)).and_then(|n| n.text()).map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
        Some(Found {
            model: first("modelName").unwrap_or_else(|| "FRITZ!Box".into()),
            note: Some("identifiant et mot de passe d'un utilisateur de la box avec le droit Smart Home".into()),
            device_id: first("serialNumber").or_else(|| first("UDN")),
            firmware: first("Display"),
            ..Found::default()
        })
    }
}

module!(Fritz);

#[cfg(test)]
mod tests;
