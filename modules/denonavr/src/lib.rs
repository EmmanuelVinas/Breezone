//! Denon and Marantz AV receivers (main zone), on the local network, as `denonavr` (Home
//! Assistant) does: receivers since 2016 answer `AppCommand.xml` on port 8080, older ones the XML
//! pages of port 80; both take the commands of the serial protocol (`PWON`, `MV45`, `SIGAME`…)
//! through `formiPhoneAppDirect.xml`.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, module, serde_json, Described, Driver, Error, Found, Result, State, Value};
use serde_json::json;
use std::cell::RefCell;

const TIMEOUT_MS: u32 = 4_000;

/// Names of the inputs and the code of the serial protocol that selects them.
const CODES: &[(&str, &str)] = &[
    ("TV AUDIO", "TV"),
    ("iPod/USB", "USB/IPOD"),
    ("Bluetooth", "BT"),
    ("Blu-ray", "BD"),
    ("CBL/SAT", "SAT/CBL"),
    ("NETWORK", "NET"),
    ("Media Player", "MPLAY"),
    ("AUX", "AUX1"),
    ("Tuner", "TUNER"),
    ("FM", "TUNER"),
    ("Online Music", "NET"),
    ("Internet Radio", "IRADIO"),
    ("Media Server", "SERVER"),
    ("Favorites", "FAVORITES"),
];

fn code_of(name: &str) -> String {
    CODES.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, c)| c.to_string()).unwrap_or_else(|| name.to_uppercase())
}

/// The text of each `<tag>…</tag>` in `xml`, in order.
fn all<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
    let mut out = vec![];
    let mut rest = xml;
    while let Some(i) = rest.find(&open) {
        let after = &rest[i + open.len()..];
        let Some(j) = after.find(&close) else { break };
        out.push(&after[..j]);
        rest = &after[j + close.len()..];
    }
    out
}

fn first<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    all(xml, tag).into_iter().next()
}

fn unescape(s: &str) -> String {
    s.trim().replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'")
}

/// An input: its name in the receiver (renamed or not) and its code.
#[derive(Clone, Debug, PartialEq)]
pub struct Input {
    pub name: String,
    pub code: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub on: bool,
    /// dB, -80 (silence) to +18.
    pub volume_db: Option<f64>,
    pub muted: bool,
    pub source: Option<String>,
}

#[derive(Clone, Debug)]
struct Receiver {
    /// `host:port` of its HTTP API.
    base: String,
    /// It answers `AppCommand.xml` (2016 and later).
    app_command: bool,
    model: String,
    name: String,
    serial: Option<String>,
    inputs: Vec<Input>,
}

pub struct Denon {
    host: String,
    serial: Option<String>,
    receiver: RefCell<Option<Receiver>>,
}

/// What `AppCommand.xml` says of the main zone, its commands in the order asked.
pub fn parse_app_command(xml: &str) -> Status {
    let cmds = all(xml, "cmd");
    let zone1 = |i: usize| cmds.get(i).and_then(|c| first(c, "zone1"));
    Status {
        on: zone1(0).is_some_and(|z| z.trim().eq_ignore_ascii_case("ON")),
        volume_db: zone1(1).and_then(|z| first(z, "volume")).and_then(|v| v.trim().parse().ok()),
        muted: zone1(2).is_some_and(|z| z.trim().eq_ignore_ascii_case("on")),
        source: zone1(3).and_then(|z| first(z, "source")).map(unescape),
    }
}

/// What the main zone's status page says (receivers before 2016).
pub fn parse_status(xml: &str) -> Status {
    let value = |tag: &str| first(xml, tag).and_then(|t| first(t, "value")).map(unescape);
    Status {
        on: value("ZonePower").or_else(|| value("Power")).is_some_and(|p| p.eq_ignore_ascii_case("ON")),
        volume_db: value("MasterVolume").and_then(|v| v.parse().ok()),
        muted: value("Mute").is_some_and(|m| m.eq_ignore_ascii_case("on")),
        source: value("InputFuncSelect"),
    }
}

/// The inputs in use, from their renaming and deletion (`AppCommand.xml`).
pub fn parse_app_inputs(rename: &str, deleted: &str) -> Vec<Input> {
    let gone: Vec<String> = all(deleted, "list").into_iter().filter(|l| first(l, "use").is_some_and(|u| u.trim() == "0")).filter_map(|l| first(l, "name").map(unescape)).collect();
    all(rename, "list")
        .into_iter()
        .filter_map(|l| {
            let name = unescape(first(l, "name")?);
            let shown = first(l, "rename").map(unescape).filter(|r| !r.is_empty()).unwrap_or_else(|| name.clone());
            (!gone.contains(&name)).then(|| Input { name: shown, code: code_of(&name) })
        })
        .collect()
}

/// The inputs in use, from the main zone's page (receivers before 2016).
pub fn parse_page_inputs(xml: &str) -> Vec<Input> {
    // Some lists nest each value in a second `<value>`.
    let values = |tag: &str| first(xml, tag).map(|t| all(t, "value").into_iter().map(|v| unescape(&v.replace("<value>", ""))).collect::<Vec<_>>()).unwrap_or_default();
    let (funcs, renamed, used) = (values("InputFuncList"), values("RenameSource"), values("SourceDelete"));
    funcs
        .iter()
        .enumerate()
        .filter(|(i, _)| used.get(*i).is_none_or(|u| u != "DEL"))
        .map(|(i, f)| Input { name: renamed.get(i).filter(|r| !r.is_empty()).cloned().unwrap_or_else(|| f.clone()), code: code_of(f) })
        .collect()
}

/// dB (-80 to +18) and Breezone's volume (0 to 100).
fn percent(db: f64) -> i64 {
    (((db + 80.0) / 98.0 * 100.0).round() as i64).clamp(0, 100)
}

impl Denon {
    fn get(&self, base: &str, path: &str) -> Result<String> {
        let a = host::request("GET", &format!("http://{base}{path}"), &[], None, TIMEOUT_MS)?;
        if a.status != 200 {
            return Err(Error::Unreachable(format!("{base}{path}: HTTP {}", a.status)));
        }
        Ok(String::from_utf8_lossy(&a.body).into_owned())
    }

    fn app_command(&self, base: &str, commands: &[&str]) -> Result<String> {
        let body = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?><tx>{}</tx>", commands.iter().map(|c| format!("<cmd id=\"1\">{c}</cmd>")).collect::<String>());
        let a = host::request("POST", &format!("http://{base}/goform/AppCommand.xml"), &[("Content-Type", "text/xml")], Some(body.as_bytes()), TIMEOUT_MS)?;
        if a.status != 200 {
            return Err(Error::Unreachable(format!("{base}: HTTP {}", a.status)));
        }
        Ok(String::from_utf8_lossy(&a.body).into_owned())
    }

    fn receiver(&self) -> Result<Receiver> {
        if let Some(r) = self.receiver.borrow().clone() {
            return Ok(r);
        }
        let host_ = &self.host;
        let modern = format!("{host_}:8080");
        let r = if let Ok(info) = self.get(&modern, "/goform/Deviceinfo.xml") {
            let model = model_of(&info);
            let named = self.app_command(&modern, &["GetFriendlyName", "GetRenameSource", "GetDeletedSource"])?;
            let cmds = all(&named, "cmd");
            let name = cmds.first().and_then(|c| first(c, "friendlyname")).map(unescape).unwrap_or_else(|| model.clone());
            let inputs = parse_app_inputs(cmds.get(1).copied().unwrap_or_default(), cmds.get(2).copied().unwrap_or_default());
            Receiver { base: modern, app_command: true, serial: serial_of(&info), model, name, inputs }
        } else {
            let page = self.get(host_, "/goform/formMainZone_MainZoneXml.xml")?;
            if first(&page, "InputFuncList").is_none() && first(&page, "Power").is_none() {
                return Err(Error::Invalid(format!("{host_} is not a Denon or Marantz receiver")));
            }
            let info = self.get(host_, "/goform/Deviceinfo.xml").unwrap_or_default();
            let model = model_of(&info);
            let name = first(&page, "FriendlyName").and_then(|t| first(t, "value")).map(unescape).unwrap_or_else(|| model.clone());
            // The inputs are on the status page of some models, on the main zone's of others.
            let status = self.get(host_, "/goform/formMainZone_MainZoneXmlStatus.xml").unwrap_or_default();
            let inputs = parse_page_inputs(if first(&status, "InputFuncList").is_some() { &status } else { &page });
            Receiver { base: host_.clone(), app_command: false, serial: serial_of(&info), model, name, inputs }
        };
        if let (Some(expected), Some(found)) = (&self.serial, &r.serial) {
            if expected != found {
                return Err(Error::Unreachable(format!("{host_} is now another receiver ({found}): give its new address")));
            }
        }
        *self.receiver.borrow_mut() = Some(r.clone());
        Ok(r)
    }

    fn status(&self, r: &Receiver) -> Result<Status> {
        if r.app_command {
            Ok(parse_app_command(&self.app_command(&r.base, &["GetAllZonePowerStatus", "GetAllZoneVolume", "GetAllZoneMuteStatus", "GetAllZoneSource"])?))
        } else {
            Ok(parse_status(&self.get(&r.base, "/goform/formMainZone_MainZoneXmlStatus.xml")?))
        }
    }

    /// A command of the serial protocol (`PWON`, `MV45`…).
    fn send(&self, r: &Receiver, command: &str) -> Result<()> {
        let encoded = command.replace(' ', "%20").replace('/', "%2F");
        self.get(&r.base, &format!("/goform/formiPhoneAppDirect.xml?{encoded}")).map(|_| ())
    }
}

/// The model of `Deviceinfo.xml` (`*AVR-X2000`: the star marks a model of the American market).
fn model_of(info: &str) -> String {
    first(info, "ModelName").map(|m| unescape(m).trim_start_matches('*').to_string()).filter(|m| !m.is_empty()).unwrap_or_else(|| "Denon AVR".into())
}

/// The serial number of `Deviceinfo.xml`, or its MAC address.
fn serial_of(info: &str) -> Option<String> {
    first(info, "SerialNumber").or_else(|| first(info, "MacAddress")).map(|s| unescape(s).to_lowercase()).filter(|s| !s.is_empty())
}

impl Driver for Denon {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default().to_string();
        if host_.is_empty() || !host_.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')) {
            return Err(Error::Invalid("invalid receiver address".into()));
        }
        let serial = config["device_id"].as_str().map(str::to_lowercase).filter(|s| !s.is_empty());
        Ok(Denon { host: host_, serial, receiver: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let r = self.receiver()?;
        let identity = r.serial.as_ref().map(|s| format!("denonavr-{s}"));
        Ok(Described { model: r.model.clone(), firmware: None, identity, devices: vec![device("main", "media.tv", &["media.tv@1"], r.name.clone())] })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let r = self.receiver()?;
        let s = self.status(&r)?;
        let mut out = State::new();
        out.insert("on".into(), json!(s.on));
        if let Some(db) = s.volume_db {
            out.insert("volume".into(), json!(percent(db)));
        }
        out.insert("muted".into(), json!(s.muted));
        if let Some(src) = &s.source {
            let shown =
                r.inputs.iter().find(|i| i.code.eq_ignore_ascii_case(&code_of(src)) || i.name.eq_ignore_ascii_case(src)).map(|i| i.name.clone()).unwrap_or_else(|| src.clone());
            out.insert("input".into(), json!(shown));
        }
        out.insert("inputs".into(), json!(r.inputs.iter().map(|i| &i.name).collect::<Vec<_>>()));
        out.insert("model".into(), json!(r.model));
        Ok(vec![("main".into(), out)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if (reference, trait_name) != ("main", "media.tv") {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        let r = self.receiver()?;
        let mut commands = vec![];
        match action {
            "set" => {
                if let Some(on) = params.get("on").and_then(Value::as_bool) {
                    commands.push(if on { "ZMON".to_string() } else { "ZMOFF".to_string() });
                }
                if let Some(v) = params.get("volume").and_then(Value::as_f64) {
                    // `MV` takes 00 to 98 (80 is 0 dB).
                    commands.push(format!("MV{:02}", ((v.clamp(0.0, 100.0) / 100.0 * 98.0).round() as i64).clamp(0, 98)));
                }
                if let Some(m) = params.get("muted").and_then(Value::as_bool) {
                    commands.push(if m { "MUON".into() } else { "MUOFF".into() });
                }
            }
            "select_input" => {
                let wanted = params.get("input").and_then(Value::as_str).unwrap_or_default();
                let input = r.inputs.iter().find(|i| i.name.eq_ignore_ascii_case(wanted)).ok_or_else(|| Error::Invalid(format!("{wanted}: no such input")))?;
                commands.push(format!("SI{}", input.code));
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        if commands.is_empty() {
            return Err(Error::Invalid("nothing to change".into()));
        }
        for c in commands {
            self.send(&r, &c)?;
        }
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        // Only what announced itself: a receiver page is asked of no other host.
        announced?;
        let me = Denon { host: host_.to_string(), serial: None, receiver: RefCell::default() };
        let r = me.receiver().ok()?;
        Some(Found { model: r.model.clone(), note: Some(format!("« {} »", r.name)), device_id: r.serial.clone(), ..Found::default() })
    }
}

module!(Denon);
