//! Roku players and Roku TVs (TCL, Hisense, Sharp…), on the local network: Roku's External
//! Control Protocol on port 8060, as `rokuecp` (Home Assistant) does. `query/device-info` tells
//! the device and whether it is on, `query/apps` and `query/active-app` the channels, and
//! `keypress` / `launch` drive it.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, module, serde_json, Described, Driver, Error, Found, Result, State, Value};
use serde_json::json;
use std::cell::RefCell;

const PORT: u16 = 8060;
const TIMEOUT_MS: u32 = 4_000;

/// Breezone's keys and Roku's.
const KEYS: &[(&str, &str)] = &[
    ("up", "Up"),
    ("down", "Down"),
    ("left", "Left"),
    ("right", "Right"),
    ("ok", "Select"),
    ("back", "Back"),
    ("home", "Home"),
    ("menu", "Info"),
    ("info", "Info"),
    ("play_pause", "Play"),
    ("volume_up", "VolumeUp"),
    ("volume_down", "VolumeDown"),
    ("mute", "VolumeMute"),
    ("channel_up", "ChannelUp"),
    ("channel_down", "ChannelDown"),
];

/// The text of the first `<tag …>…</tag>`.
fn text<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let start = xml.find(&format!("<{tag}"))?;
    let after = &xml[start..];
    let open_end = after.find('>')?;
    if after[..open_end].ends_with('/') {
        return Some("");
    }
    let body = &after[open_end + 1..];
    Some(&body[..body.find(&format!("</{tag}>"))?])
}

fn unescape(s: &str) -> String {
    s.trim().replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'")
}

/// An attribute of the opening tag `tag`.
fn attr(tag: &str, name: &str) -> Option<String> {
    let key = format!("{name}=\"");
    let i = tag.find(&key)? + key.len();
    Some(unescape(&tag[i..i + tag[i..].find('"')?]))
}

/// A channel or an input: `(id, kind, name)`.
#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub id: String,
    pub kind: String,
    pub name: String,
}

/// The `<app …>name</app>` of a list.
pub fn apps(xml: &str) -> Vec<App> {
    let mut out = vec![];
    let mut rest = xml;
    while let Some(i) = rest.find("<app ") {
        let after = &rest[i..];
        let Some(open_end) = after.find('>') else { break };
        let open = &after[..open_end];
        let body = &after[open_end + 1..];
        let Some(close) = body.find("</app>") else { break };
        if let Some(id) = attr(open, "id") {
            out.push(App { id, kind: attr(open, "type").unwrap_or_default(), name: unescape(&body[..close]) });
        }
        rest = &body[close..];
    }
    out
}

#[derive(Clone, Debug)]
struct Info {
    serial: String,
    model: String,
    name: String,
    firmware: Option<String>,
    tv: bool,
    on: bool,
}

pub struct Roku {
    host: String,
    serial: Option<String>,
    apps: RefCell<Option<Vec<App>>>,
}

fn port_of(host: &str) -> String {
    if host.contains(':') {
        host.to_string()
    } else {
        format!("{host}:{PORT}")
    }
}

fn parse_info(xml: &str) -> Option<Info> {
    let field = |t: &str| text(xml, t).map(unescape).filter(|v| !v.is_empty());
    let serial = field("serial-number").or_else(|| field("device-id"))?.to_lowercase();
    let model = field("model-name").unwrap_or_else(|| "Roku".into());
    let name = field("user-device-name").or_else(|| field("friendly-device-name")).or_else(|| field("default-device-name")).unwrap_or_else(|| model.clone());
    let tv = field("is-tv").as_deref() == Some("true");
    // A player is always on; a TV is on when its screen is.
    let on = !tv || field("power-mode").as_deref() == Some("PowerOn");
    Some(Info { serial, model, name, firmware: field("software-version"), tv, on })
}

impl Roku {
    fn get(&self, path: &str) -> Result<String> {
        let a = host::request("GET", &format!("http://{}/{path}", port_of(&self.host)), &[], None, TIMEOUT_MS)?;
        match a.status {
            200 => Ok(String::from_utf8_lossy(&a.body).into_owned()),
            403 => Err(Error::Invalid(
                "the Roku refuses control from the network: Settings › System › Advanced system settings › Control by mobile apps › Network access: Default".into(),
            )),
            s => Err(Error::Unreachable(format!("{}: HTTP {s}", self.host))),
        }
    }

    fn post(&self, path: &str) -> Result<()> {
        let a = host::request("POST", &format!("http://{}/{path}", port_of(&self.host)), &[], Some(b""), TIMEOUT_MS)?;
        match a.status {
            200..=204 => Ok(()),
            403 => Err(Error::Invalid(
                "the Roku refuses control from the network: Settings › System › Advanced system settings › Control by mobile apps › Network access: Default".into(),
            )),
            s => Err(Error::Unreachable(format!("{}: HTTP {s}", self.host))),
        }
    }

    fn info(&self) -> Result<Info> {
        let xml = self.get("query/device-info")?;
        let info = parse_info(&xml).ok_or_else(|| Error::Invalid(format!("{} is not a Roku", self.host)))?;
        if let Some(expected) = &self.serial {
            if *expected != info.serial {
                return Err(Error::Unreachable(format!("{} is now another Roku ({}): give its new address", self.host, info.serial)));
            }
        }
        Ok(info)
    }

    fn apps(&self) -> Result<Vec<App>> {
        if let Some(a) = self.apps.borrow().clone() {
            return Ok(a);
        }
        let a = apps(&self.get("query/apps")?);
        *self.apps.borrow_mut() = Some(a.clone());
        Ok(a)
    }
}

impl Driver for Roku {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default().to_string();
        if host_.is_empty() || !host_.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':')) {
            return Err(Error::Invalid("invalid Roku address".into()));
        }
        let serial = config["device_id"].as_str().map(str::to_lowercase).filter(|s| !s.is_empty());
        Ok(Roku { host: host_, serial, apps: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let i = self.info()?;
        Ok(Described {
            model: i.model.clone(),
            firmware: i.firmware.clone(),
            identity: Some(format!("roku-{}", i.serial)),
            devices: vec![device("tv", "media.tv", &["media.tv@1"], i.name.clone())],
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let i = self.info()?;
        let all = self.apps()?;
        let mut s = State::new();
        s.insert("on".into(), json!(i.on));
        s.insert("model".into(), json!(i.model));
        let channels: Vec<&String> = all.iter().filter(|a| a.kind != "tvin").map(|a| &a.name).collect();
        let inputs: Vec<&String> = all.iter().filter(|a| a.kind == "tvin").map(|a| &a.name).collect();
        s.insert("apps".into(), json!(channels));
        if !inputs.is_empty() {
            s.insert("inputs".into(), json!(inputs));
        }
        if i.on {
            let active = apps(&self.get("query/active-app")?);
            if let Some(a) = active.first() {
                let key = if a.kind == "tvin" { "input" } else { "app" };
                s.insert(key.into(), json!(a.name));
            }
        }
        Ok(vec![("tv".into(), s)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if (reference, trait_name) != ("tv", "media.tv") {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        let text_param = |k: &str| params.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let pick = |name: &str, tvin: bool| -> Result<String> {
            self.apps()?
                .into_iter()
                .find(|a| (a.kind == "tvin") == tvin && a.name.eq_ignore_ascii_case(name))
                .map(|a| a.id)
                .ok_or_else(|| Error::Invalid(format!("{name}: not on this Roku")))
        };
        match action {
            "set" => {
                if params.contains_key("volume") {
                    return Err(Error::Unsupported("a Roku takes the volume by steps only: volume keys".into()));
                }
                match (params.get("on").and_then(Value::as_bool), params.get("muted").and_then(Value::as_bool)) {
                    (Some(on), _) => {
                        if !self.info()?.tv {
                            return Err(Error::Unsupported("a Roku player cannot be switched off".into()));
                        }
                        self.post(&format!("keypress/{}", if on { "PowerOn" } else { "PowerOff" }))?;
                    }
                    (None, Some(_)) => self.post("keypress/VolumeMute")?,
                    _ => return Err(Error::Invalid("nothing to change".into())),
                }
            }
            "launch_app" => self.post(&format!("launch/{}", pick(&text_param("app"), false)?))?,
            "select_input" => self.post(&format!("launch/{}", pick(&text_param("input"), true)?))?,
            "key" => {
                let key = text_param("key");
                let roku = KEYS.iter().find(|(b, _)| *b == key).map(|(_, r)| *r).ok_or_else(|| Error::Invalid(format!("{key}: no such key")))?;
                self.post(&format!("keypress/{roku}"))?;
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let a = host::request("GET", &format!("http://{}/query/device-info", port_of(host_)), &[], None, 2_000).ok()?;
        let i = parse_info(&String::from_utf8_lossy(&a.body))?;
        Some(Found { model: i.model.clone(), note: Some(format!("« {} »", i.name)), device_id: Some(i.serial), firmware: i.firmware, ..Found::default() })
    }
}

module!(Roku);
