//! LIFX lights and switches, on the local network: the LAN protocol (UDP 56700), as `aiolifx`
//! (Home Assistant) uses it. A light: on, brightness, white and colour (a strip or a tile takes
//! one colour); a LIFX Switch: each of its relays. The bulb answers to the port it is asked from.

pub mod products;
pub mod proto;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, module, serde_json, Described, DeviceInfo, Driver, Error, Found, Result, State, Value};
use proto::*;
use serde_json::json;
use std::cell::{Cell, RefCell};

const TRIES: usize = 3;
const ANSWER_MS: u32 = 500;
const RELAYS: u8 = 4;

#[derive(Clone, Debug)]
struct Info {
    mac: String,
    label: String,
    product: u32,
    firmware: Option<String>,
    /// The relays of a switch that answer.
    relays: Vec<u8>,
}

pub struct Lifx {
    host: String,
    sequence: Cell<u8>,
    info: RefCell<Option<Info>>,
}

/// What LIFX says of a product: name, colour, relays, warmest and coolest white.
pub fn product(id: u32) -> (&'static str, bool, bool, u16, u16) {
    products::PRODUCTS.iter().find(|p| p.0 == id).map(|p| (p.1, p.2, p.3, p.4, p.5)).unwrap_or(("LIFX", true, false, 1500, 9000))
}

/// A hue (0–360) and saturation (0–1) as "#rrggbb", at full brightness.
pub fn hex_of(h: f64, s: f64) -> String {
    let c = s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let (r, g, b) = match (h / 60.0) as i32 {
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

/// "#rrggbb" as a hue (0–360) and saturation (0–1).
pub fn hue_of(hex: &str) -> Option<(f64, f64)> {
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
    Some((hue, if max == 0.0 { 0.0 } else { d / max }))
}

fn percent(v: u16) -> i64 {
    (v as f64 * 100.0 / 65535.0).round() as i64
}

impl Lifx {
    fn next(&self) -> u8 {
        let s = self.sequence.get().wrapping_add(1);
        self.sequence.set(s);
        s
    }

    /// Asks and waits for the answer of type `want` (or the acknowledgement).
    fn ask(&self, kind: u16, payload: &[u8], want: u16) -> Result<Packet> {
        let sub = host::udp(&format!("udp://{}:{PORT}", self.host))?;
        let sequence = self.next();
        let message = message(kind, sequence, want == ACK, want != ACK, payload);
        let mut answer = None;
        'tries: for _ in 0..TRIES {
            host::send(sub, &message)?;
            while let Ok(bytes) = host::receive(sub, ANSWER_MS) {
                let Some(p) = parse(&bytes) else { continue };
                if p.source != SOURCE || p.sequence != sequence {
                    continue;
                }
                if p.kind == want || p.kind == STATE_UNHANDLED {
                    answer = Some(p);
                    break 'tries;
                }
            }
        }
        host::unsubscribe(sub);
        let p = answer.ok_or_else(|| Error::Unreachable(format!("no LIFX device answers at {}", self.host)))?;
        if p.kind == STATE_UNHANDLED {
            return Err(Error::Unsupported(format!("LIFX: message {kind} not handled")));
        }
        Ok(p)
    }

    fn info(&self) -> Result<Info> {
        if let Some(i) = self.info.borrow().clone() {
            return Ok(i);
        }
        let version = self.ask(GET_VERSION, &[], STATE_VERSION)?;
        let product_id = u32_at(&version.payload, 4);
        let label = label(&self.ask(GET_LABEL, &[], STATE_LABEL)?.payload);
        let firmware = self.ask(GET_HOST_FIRMWARE, &[], STATE_HOST_FIRMWARE).ok().map(|p| format!("{}.{}", u16_at(&p.payload, 18), u16_at(&p.payload, 16)));
        let relays = if product(product_id).2 { (0..RELAYS).filter(|&i| self.ask(GET_RPOWER, &[i], STATE_RPOWER).is_ok()).collect() } else { vec![] };
        let info = Info { mac: version.mac, label, product: product_id, firmware, relays };
        *self.info.borrow_mut() = Some(info.clone());
        Ok(info)
    }

    fn devices(&self, info: &Info) -> Vec<DeviceInfo> {
        let name = if info.label.is_empty() { product(info.product).0.to_string() } else { info.label.clone() };
        if product(info.product).2 {
            return info
                .relays
                .iter()
                .map(|i| {
                    let n = if info.relays.len() == 1 { name.clone() } else { format!("{name} {}", i + 1) };
                    device(format!("relay:{i}"), "switch.relay", &["switch.relay@1"], n)
                })
                .collect();
        }
        vec![device("light", "light", &["light@1"], name)]
    }

    fn light(&self) -> Result<(Hsbk, bool)> {
        let p = self.ask(LIGHT_GET, &[], LIGHT_STATE)?;
        Ok((Hsbk::read(&p.payload), u16_at(&p.payload, 10) > 0))
    }
}

impl Driver for Lifx {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default().to_string();
        if host_.is_empty() || !host_.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')) {
            return Err(Error::Invalid("invalid LIFX address".into()));
        }
        Ok(Lifx { host: host_, sequence: Cell::new(0), info: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let info = self.info()?;
        Ok(Described {
            model: product(info.product).0.to_string(),
            firmware: info.firmware.clone(),
            identity: Some(format!("lifx-{}", info.mac.replace(':', ""))),
            devices: self.devices(&info),
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let info = self.info()?;
        let (_, color, _, warmest, coolest) = product(info.product);
        let mut out = vec![];
        for d in self.devices(&info) {
            let mut s = State::new();
            if let Some(i) = d.reference.strip_prefix("relay:") {
                let i: u8 = i.parse().unwrap_or_default();
                let p = self.ask(GET_RPOWER, &[i], STATE_RPOWER)?;
                s.insert("on".into(), json!(u16_at(&p.payload, 1) > 0));
            } else {
                let (hsbk, on) = self.light()?;
                s.insert("on".into(), json!(on));
                s.insert("brightness".into(), json!(percent(hsbk.brightness)));
                if warmest != coolest {
                    s.insert("color_temp_min".into(), json!(warmest));
                    s.insert("color_temp_max".into(), json!(coolest));
                }
                if color && hsbk.saturation > 0 {
                    s.insert("mode".into(), json!("color"));
                    s.insert("color".into(), json!(hex_of(hsbk.hue as f64 * 360.0 / 65536.0, hsbk.saturation as f64 / 65535.0)));
                } else {
                    s.insert("mode".into(), json!("white"));
                    s.insert("color_temp".into(), json!(hsbk.kelvin));
                }
            }
            out.push((d.reference, s));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let info = self.info()?;
        if !self.devices(&info).iter().any(|d| d.reference == reference) || action != "set" {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        if let Some(i) = reference.strip_prefix("relay:") {
            let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("on is needed".into()))?;
            let mut payload = vec![i.parse::<u8>().unwrap_or_default()];
            payload.extend(if on { u16::MAX } else { 0 }.to_le_bytes());
            self.ask(SET_RPOWER, &payload, ACK)?;
            return Ok(());
        }
        let (_, color, _, warmest, coolest) = product(info.product);
        let duration = params.get("transition_ms").and_then(Value::as_u64).unwrap_or(250).min(30_000) as u32;
        let brightness = params.get("brightness").and_then(Value::as_i64);
        let kelvin = params.get("color_temp").and_then(Value::as_i64);
        let hex = params.get("color").and_then(Value::as_str);
        if brightness.is_some() || kelvin.is_some() || hex.is_some() {
            let (mut hsbk, _) = self.light()?;
            if let Some(b) = brightness {
                hsbk.brightness = (b.clamp(1, 100) as f64 * 65535.0 / 100.0).round() as u16;
            }
            if let Some(k) = kelvin {
                hsbk.kelvin = k.clamp(warmest as i64, coolest.max(warmest) as i64) as u16;
                hsbk.saturation = 0;
            }
            if let Some(hex) = hex {
                if !color {
                    return Err(Error::Unsupported("this LIFX light has no colour".into()));
                }
                let (h, s) = hue_of(hex).ok_or_else(|| Error::Invalid(format!("not a colour: {hex}")))?;
                hsbk.hue = ((h / 360.0 * 65536.0).round() as u32 % 65536) as u16;
                hsbk.saturation = (s * 65535.0).round() as u16;
            }
            let mut payload = vec![0u8];
            payload.extend(hsbk.bytes());
            payload.extend(duration.to_le_bytes());
            self.ask(LIGHT_SET_COLOR, &payload, ACK)?;
        }
        if let Some(on) = params.get("on").and_then(Value::as_bool) {
            let mut payload = if on { u16::MAX } else { 0 }.to_le_bytes().to_vec();
            payload.extend(duration.to_le_bytes());
            self.ask(LIGHT_SET_POWER, &payload, ACK)?;
        }
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        let reply = announced?.get("udp")?.get("reply")?.as_str()?;
        let bytes: Vec<u8> = (0..reply.len() / 2).filter_map(|i| u8::from_str_radix(reply.get(i * 2..i * 2 + 2)?, 16).ok()).collect();
        let p = parse(&bytes)?;
        if p.kind != STATE_SERVICE {
            return None;
        }
        let me = Lifx::open(json!({"host": host_}), None).ok()?;
        let model = me.ask(GET_VERSION, &[], STATE_VERSION).ok().map(|v| product(u32_at(&v.payload, 4)).0.to_string()).unwrap_or_else(|| "LIFX".into());
        Some(Found { model, device_id: Some(p.mac.clone()), mac: Some(p.mac), ..Found::default() })
    }
}

module!(Lifx);
