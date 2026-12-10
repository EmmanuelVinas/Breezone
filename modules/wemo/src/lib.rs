//! Belkin WeMo plugs, light switches and dimmers, and the Insight plug with its power, on the
//! local network: UPnP (SOAP over HTTP), as `pywemo` (Home Assistant) speaks it. `setup.xml`
//! describes the device; `GetBinaryState` and `SetBinaryState` read and switch it, and
//! `GetInsightParams` gives the measures of an Insight.
//!
//! A WeMo moves its port between 49151 and 49159 when it restarts: the module looks for it
//! again when the one it knew stops answering, and checks it is still the same device.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, module, serde_json, Described, Driver, Error, Found, Result, State, Value};
use serde_json::json;
use std::cell::{Cell, RefCell};

/// The ports a WeMo listens on, the most common first.
const PORTS: &[u16] = &[49153, 49152, 49154, 49151, 49155, 49156, 49157, 49158, 49159];
const PROBE_MS: u32 = 1500;
const TIMEOUT_MS: u32 = 5000;
const BASIC: (&str, &str) = ("basicevent", "urn:Belkin:service:basicevent:1");
const INSIGHT: (&str, &str) = ("insight", "urn:Belkin:service:insight:1");

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// A plug or a light switch.
    Switch,
    /// A plug that measures what it gives.
    Insight,
    Dimmer,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Description {
    pub udn: String,
    pub name: String,
    pub model: String,
    pub firmware: Option<String>,
    pub mac: Option<String>,
    pub kind: Option<Kind>,
}

/// The text between `<tag>` and `</tag>`.
fn tag<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let start = xml.find(&format!("<{name}>"))? + name.len() + 2;
    let end = xml[start..].find(&format!("</{name}>"))? + start;
    Some(xml[start..end].trim())
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// What the UDN tells of the device (`uuid:Socket-1_0-…`, `uuid:Insight-1_0-…`…).
pub fn kind_of(udn: &str) -> Option<Kind> {
    let u = udn.strip_prefix("uuid:").unwrap_or(udn);
    if u.starts_with("Insight") {
        Some(Kind::Insight)
    } else if u.starts_with("Dimmer") {
        Some(Kind::Dimmer)
    } else if ["Socket", "Lightswitch", "OutdoorPlug"].iter().any(|p| u.starts_with(p)) {
        Some(Kind::Switch)
    } else {
        None
    }
}

/// `setup.xml`, read; `None` when it is not a WeMo's.
pub fn describe_xml(xml: &str) -> Option<Description> {
    if !xml.contains("urn:Belkin:device") {
        return None;
    }
    let udn = tag(xml, "UDN")?.to_string();
    let model = tag(xml, "modelName").map(unescape).unwrap_or_else(|| "WeMo".into());
    let name = tag(xml, "friendlyName").map(unescape).filter(|n| !n.is_empty()).unwrap_or_else(|| format!("WeMo {model}"));
    let mac = tag(xml, "macAddress").map(str::to_lowercase).filter(|m| m.len() == 12);
    Some(Description { kind: kind_of(&udn), udn, name, model, firmware: tag(xml, "firmwareVersion").map(str::to_string), mac })
}

fn envelope(service: &str, action: &str, args: &[(&str, String)]) -> String {
    let args: String = args.iter().map(|(k, v)| format!("<{k}>{v}</{k}>")).collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:{action} xmlns:u=\"{service}\">{args}</u:{action}></s:Body></s:Envelope>"
    )
}

/// The measures of an Insight: `state|last change|on for|on today|on total|period|wifi|mW|today mW·min|total mW·min|threshold`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measures {
    pub on: bool,
    pub watts: f64,
    pub kwh: f64,
}

pub fn measures(params: &str) -> Option<Measures> {
    let p: Vec<&str> = params.split('|').collect();
    let num = |i: usize| p.get(i)?.trim().parse::<f64>().ok();
    if p.len() < 10 {
        return None;
    }
    Some(Measures { on: num(0)? != 0.0, watts: (num(7)? / 1000.0 * 10.0).round() / 10.0, kwh: (num(9)? / 60_000_000.0 * 1000.0).round() / 1000.0 })
}

pub struct Wemo {
    host: String,
    /// The device this source was added for (its UDN).
    udn: Option<String>,
    port: Cell<Option<u16>>,
    description: RefCell<Option<Description>>,
}

impl Wemo {
    fn setup(&self, port: u16) -> Option<Description> {
        let a = host::request("GET", &format!("http://{}:{port}/setup.xml", self.host), &[], None, PROBE_MS).ok()?;
        let d = describe_xml(&String::from_utf8_lossy(&a.body)).filter(|_| a.status == 200)?;
        if self.udn.as_ref().is_some_and(|u| *u != d.udn) {
            return None;
        }
        Some(d)
    }

    /// The port it answers on now, and what it is.
    fn find(&self) -> Result<(u16, Description)> {
        let known = self.port.get();
        for port in known.into_iter().chain(PORTS.iter().copied().filter(|p| Some(*p) != known)) {
            if let Some(d) = self.setup(port) {
                self.port.set(Some(port));
                *self.description.borrow_mut() = Some(d.clone());
                return Ok((port, d));
            }
        }
        self.port.set(None);
        Err(Error::Unreachable(match &self.udn {
            Some(_) => format!("the WeMo at {} does not answer, or another device has its address", self.host),
            None => format!("no WeMo answers at {}", self.host),
        }))
    }

    fn description(&self) -> Result<Description> {
        let known = self.description.borrow().clone();
        match known {
            Some(d) => Ok(d),
            None => self.find().map(|(_, d)| d),
        }
    }

    fn call_at(&self, port: u16, (name, service): (&str, &str), action: &str, args: &[(&str, String)]) -> Result<String> {
        let url = format!("http://{}:{port}/upnp/control/{name}1", self.host);
        let soap_action = format!("\"{service}#{action}\"");
        let body = envelope(service, action, args);
        let headers = [("Content-Type", "text/xml; charset=\"utf-8\""), ("SOAPACTION", soap_action.as_str())];
        let a = host::request("POST", &url, &headers, Some(body.as_bytes()), TIMEOUT_MS)?;
        let text = String::from_utf8_lossy(&a.body).into_owned();
        if a.status != 200 || text.contains(":Fault>") {
            return Err(Error::Unsupported(format!("WeMo {action}: {}", tag(&text, "errorDescription").or_else(|| tag(&text, "faultstring")).unwrap_or("refused"))));
        }
        Ok(text)
    }

    /// A SOAP call; when the port it knew is closed, it looks for the new one and asks again.
    fn call(&self, service: (&str, &str), action: &str, args: &[(&str, String)]) -> Result<String> {
        let port = match self.port.get() {
            Some(p) => p,
            None => self.find()?.0,
        };
        match self.call_at(port, service, action, args) {
            Err(Error::Unreachable(_)) => {
                self.port.set(None);
                let (port, _) = self.find()?;
                self.call_at(port, service, action, args)
            }
            other => other,
        }
    }

    fn kind(&self) -> Result<(Description, Kind)> {
        let d = self.description()?;
        let kind = d.kind.ok_or_else(|| Error::Unsupported(format!("WeMo {}: not handled yet", d.model)))?;
        Ok((d, kind))
    }
}

impl Driver for Wemo {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host = config["host"].as_str().map(str::trim).filter(|h| !h.is_empty()).ok_or_else(|| Error::Invalid("the address of the WeMo is required".into()))?;
        // A port given with the address is only where to look first.
        let (host, port) = match host.rsplit_once(':') {
            Some((h, p)) if p.parse::<u16>().is_ok() => (h, p.parse().ok()),
            _ => (host, None),
        };
        let udn = config["device_id"].as_str().map(str::trim).filter(|u| !u.is_empty()).map(str::to_string);
        Ok(Wemo { host: host.to_string(), udn, port: Cell::new(port), description: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let (d, kind) = self.kind()?;
        let dev = match kind {
            Kind::Switch => device("plug", "switch.relay", &["switch.relay@1"], d.name.clone()),
            Kind::Insight => device("plug", "switch.relay", &["switch.relay@1", "energy.power@1", "energy.meter@1"], d.name.clone()),
            Kind::Dimmer => device("light", "light", &["light@1"], d.name.clone()),
        };
        Ok(Described { model: format!("WeMo {}", d.model), firmware: d.firmware.clone(), identity: Some(d.udn.clone()), devices: vec![dev] })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let (_, kind) = self.kind()?;
        let mut s = State::new();
        if kind == Kind::Insight {
            let answer = self.call(INSIGHT, "GetInsightParams", &[])?;
            let m = tag(&answer, "InsightParams").and_then(measures).ok_or_else(|| Error::Unreachable("unexpected measures from the WeMo Insight".into()))?;
            s.insert("on".into(), json!(m.on));
            s.insert("power".into(), json!(m.watts));
            s.insert("energy_in".into(), json!(m.kwh));
            return Ok(vec![("plug".into(), s)]);
        }
        let answer = self.call(BASIC, "GetBinaryState", &[])?;
        // `1`, or `1|1492338954|…` on some firmwares: the first number is the state.
        let state =
            tag(&answer, "BinaryState").and_then(|b| b.split('|').next()?.trim().parse::<i64>().ok()).ok_or_else(|| Error::Unreachable("unexpected state from the WeMo".into()))?;
        s.insert("on".into(), json!(state != 0));
        if kind == Kind::Dimmer {
            if let Some(b) = tag(&answer, "brightness").and_then(|b| b.parse::<i64>().ok()) {
                s.insert("brightness".into(), json!(b.clamp(0, 100)));
            }
            return Ok(vec![("light".into(), s)]);
        }
        Ok(vec![("plug".into(), s)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let (_, kind) = self.kind()?;
        let args: Vec<(&str, String)> = match (reference, trait_name, action, kind) {
            ("plug", "switch.relay", "set", Kind::Switch | Kind::Insight) => {
                let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("on is required".into()))?;
                vec![("BinaryState", u8::from(on).to_string())]
            }
            ("light", "light", "set", Kind::Dimmer) => match (params.get("on").and_then(Value::as_bool), params.get("brightness").and_then(Value::as_f64)) {
                (Some(false), _) => vec![("BinaryState", "0".into())],
                (_, Some(b)) if b <= 0.0 => vec![("BinaryState", "0".into())],
                // The dimmer takes 1 to 100; 0 it ignores.
                (_, Some(b)) => vec![("BinaryState", "1".into()), ("brightness", (b.round() as i64).clamp(1, 100).to_string())],
                (Some(true), None) => vec![("BinaryState", "1".into())],
                (None, None) => return Err(Error::Invalid("nothing to change".into())),
            },
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        };
        self.call(BASIC, "SetBinaryState", &args)?;
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let me = Wemo { host: host_.split(':').next().unwrap_or(host_).to_string(), udn: None, port: Cell::new(None), description: RefCell::default() };
        let d = PORTS[..2].iter().find_map(|p| me.setup(*p))?;
        Some(Found { model: format!("WeMo {}", d.model), device_id: Some(d.udn), firmware: d.firmware, mac: d.mac, unsupported: d.kind.is_none(), ..Found::default() })
    }
}

module!(Wemo);
