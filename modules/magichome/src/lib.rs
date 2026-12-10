//! Magic Home (LEDENET, Zengge, and the many brands of LED controllers, bulbs and plugs sold
//! with the Magic Home app), on the local network: a binary protocol on TCP port 5577, as
//! `flux_led` (Home Assistant) speaks it. One question (`81 8a 8b`) gives the whole state in
//! 14 bytes; levels, power and effects are short commands, each ended by its checksum.
//!
//! The model number (byte 1 of the state) tells what the device drives: colours only, colours
//! and one white, colours or whites, warm and cool whites, one white, or a relay. Addressable
//! strips, the oldest controllers and the newest bulbs (another protocol) are not handled yet.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, module, serde_json, Described, Driver, Error, Found, ReadUntil, Result, State, Value};
use serde_json::json;
use std::cell::RefCell;

const PORT: u16 = 5577;
const TIMEOUT_MS: u32 = 3000;
const STATE_LEN: u32 = 14;
const ON: u8 = 0x23;
const OFF: u8 = 0x24;
/// What a white light shows, from the warmest to the coolest.
const MIN_K: i64 = 2700;
const MAX_K: i64 = 6500;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Red, green and blue.
    Rgb,
    /// Colours and one white, together.
    Rgbw,
    /// Colours or one white, one at a time.
    RgbOrWhite,
    /// Colours or warm and cool whites, one at a time.
    RgbOrCct,
    /// Colours and warm and cool whites, together.
    Rgbww,
    /// Warm and cool whites.
    Cct,
    /// One white.
    Dim,
    /// A plug or a switch.
    Relay,
}

impl Kind {
    fn colours(self) -> bool {
        matches!(self, Kind::Rgb | Kind::Rgbw | Kind::RgbOrWhite | Kind::RgbOrCct | Kind::Rgbww)
    }
    fn temperatures(self) -> bool {
        matches!(self, Kind::RgbOrCct | Kind::Rgbww | Kind::Cct)
    }
}

/// How a device is written to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Model {
    pub num: u8,
    pub name: &'static str,
    pub kind: Kind,
    /// Levels in 9 bytes (warm and cool whites apart) rather than 8.
    pub nine: bool,
    /// Writes colours and whites together, never one of them alone.
    pub together: bool,
    /// Whites carried by the red (warm) and green (cool) bytes.
    pub mapped: bool,
}

const fn m(num: u8, name: &'static str, kind: Kind, nine: bool, together: bool, mapped: bool) -> Model {
    Model { num, name, kind, nine, together, mapped }
}

/// The models handled, by their number.
pub const MODELS: &[Model] = &[
    m(0x04, "Contrôleur RGBW", Kind::Rgbw, false, true, false),
    m(0x06, "Contrôleur RGBW", Kind::Rgbw, false, false, false),
    m(0x07, "Contrôleur RGBCW", Kind::RgbOrCct, true, false, false),
    m(0x08, "Contrôleur RGB avec micro", Kind::Rgb, false, true, false),
    m(0x0B, "Interrupteur", Kind::Relay, false, false, false),
    m(0x0E, "Lampadaire RGBCW", Kind::RgbOrCct, true, false, false),
    m(0x16, "Lampe magnétique blanc réglable", Kind::Cct, false, true, true),
    m(0x17, "Lampe magnétique", Kind::Dim, false, true, true),
    m(0x19, "Prise avec USB", Kind::Relay, false, false, false),
    m(0x1B, "Diffuseur lumineux", Kind::Rgb, false, false, false),
    m(0x1D, "Lampe d'appoint", Kind::Dim, false, true, true),
    m(0x1E, "Plafonnier RGBCW", Kind::RgbOrCct, true, false, false),
    m(0x21, "Ampoule blanche", Kind::Dim, false, true, true),
    m(0x25, "Contrôleur RGB et blancs", Kind::Rgbww, true, true, false),
    m(0x33, "Contrôleur RGB", Kind::Rgb, false, true, false),
    m(0x35, "Ampoule RGBCW", Kind::RgbOrCct, true, false, false),
    m(0x41, "Contrôleur variateur", Kind::Dim, false, false, true),
    m(0x44, "Ampoule RGBW", Kind::RgbOrWhite, false, false, false),
    m(0x45, "Contrôleur RGB", Kind::Rgb, false, false, false),
    m(0x52, "Ampoule blanc réglable", Kind::Cct, false, true, true),
    m(0x54, "Spot RGBW", Kind::RgbOrWhite, false, false, false),
    m(0x62, "Contrôleur blanc réglable", Kind::Cct, false, true, true),
    m(0x81, "Contrôleur RGBW", Kind::Rgbw, false, true, false),
    m(0x93, "Interrupteur", Kind::Relay, false, false, false),
    m(0x94, "Interrupteur", Kind::Relay, false, false, false),
    m(0x97, "Prise", Kind::Relay, false, false, false),
    m(0xE1, "Plafonnier blanc réglable", Kind::Cct, false, true, true),
    m(0xE2, "Plafonnier blanc réglable", Kind::Cct, false, true, true),
];

/// The bulbs of this model from this firmware on speak another protocol.
const NEWER_PROTOCOL: &[(u8, u8)] = &[(0x35, 10)];

/// The built-in effects, by their number.
pub const EFFECTS: &[(u8, &str)] = &[
    (0x25, "Fondu sept couleurs"),
    (0x26, "Fondu rouge"),
    (0x27, "Fondu vert"),
    (0x28, "Fondu bleu"),
    (0x29, "Fondu jaune"),
    (0x2A, "Fondu cyan"),
    (0x2B, "Fondu violet"),
    (0x2C, "Fondu blanc"),
    (0x2D, "Fondu rouge et vert"),
    (0x2E, "Fondu rouge et bleu"),
    (0x2F, "Fondu vert et bleu"),
    (0x30, "Clignotement sept couleurs"),
    (0x31, "Clignotement rouge"),
    (0x32, "Clignotement vert"),
    (0x33, "Clignotement bleu"),
    (0x34, "Clignotement jaune"),
    (0x35, "Clignotement cyan"),
    (0x36, "Clignotement violet"),
    (0x37, "Clignotement blanc"),
    (0x38, "Saut sept couleurs"),
];

/// The 14 bytes of the state, named.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Raw {
    pub model: u8,
    pub on: bool,
    pub pattern: u8,
    pub speed: u8,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub warm: u8,
    pub version: u8,
    pub cool: u8,
}

/// `bytes` followed by their sum.
pub fn message(bytes: &[u8]) -> Vec<u8> {
    let mut out = bytes.to_vec();
    out.push(bytes.iter().fold(0u8, |a, b| a.wrapping_add(*b)));
    out
}

pub fn parse(bytes: &[u8]) -> Result<Raw> {
    let b = bytes.get(..STATE_LEN as usize).ok_or_else(|| Error::Unreachable("short answer from the Magic Home device".into()))?;
    if b[0] != 0x81 || message(&b[..13])[13] != b[13] {
        return Err(Error::Unreachable("unexpected answer from the Magic Home device".into()));
    }
    Ok(Raw { model: b[1], on: b[2] == ON, pattern: b[3], speed: b[5], r: b[6], g: b[7], b: b[8], warm: b[9], version: b[10], cool: b[11] })
}

/// 0–255 as 0–100 %.
fn pct(level: u8) -> i64 {
    (i64::from(level) * 100 + 127) / 255
}

fn byte(percent: f64) -> u8 {
    (percent.clamp(0.0, 100.0) * 255.0 / 100.0).round() as u8
}

/// The temperature and brightness (0–255) of warm and cool whites, mixed linearly.
pub fn temperature(warm: u8, cool: u8) -> (i64, u8) {
    let total = u32::from(warm) + u32::from(cool);
    if total == 0 {
        return (MIN_K, 0);
    }
    let k = MIN_K + (i64::from(cool) * (MAX_K - MIN_K) + i64::from(total as u16) / 2) / i64::from(total);
    (k, total.min(255) as u8)
}

/// The warm and cool levels of a temperature at a brightness (0–255).
pub fn whites(kelvin: i64, brightness: u8) -> (u8, u8) {
    let k = kelvin.clamp(MIN_K, MAX_K);
    let warm = ((MAX_K - k) as f64 / (MAX_K - MIN_K) as f64 * f64::from(brightness)).round() as u8;
    (warm, brightness - warm)
}

fn hex(r: u8, g: u8, b: u8) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn rgb(color: &str) -> Option<(u8, u8, u8)> {
    let c = color.trim_start_matches('#');
    if c.len() != 6 {
        return None;
    }
    let part = |i: usize| u8::from_str_radix(c.get(i..i + 2)?, 16).ok();
    Some((part(0)?, part(2)?, part(4)?))
}

/// A colour at its full brightness, and that brightness (0–255).
fn full(r: u8, g: u8, b: u8) -> ((u8, u8, u8), u8) {
    let top = r.max(g).max(b);
    if top == 0 {
        return ((255, 255, 255), 0);
    }
    let up = |c: u8| (u32::from(c) * 255 / u32::from(top)) as u8;
    ((up(r), up(g), up(b)), top)
}

fn scaled((r, g, b): (u8, u8, u8), level: u8) -> (u8, u8, u8) {
    let at = |c: u8| (u32::from(c) * u32::from(level) / 255) as u8;
    (at(r), at(g), at(b))
}

/// What one levels command writes; `None` leaves that group as the device has it.
#[derive(Default, Debug, PartialEq)]
pub struct Levels {
    pub colour: Option<(u8, u8, u8)>,
    pub warm: Option<u8>,
    pub cool: Option<u8>,
}

/// The levels command of a model.
pub fn levels_message(model: &Model, l: &Levels) -> Vec<u8> {
    let (mut r, mut g, mut b) = l.colour.unwrap_or_default();
    let (mut warm, mut cool) = (l.warm.unwrap_or(0), l.cool.unwrap_or(0));
    if model.mapped {
        (r, g, b, warm, cool) = (warm, cool, 0, 0, 0);
    }
    let mode = if model.together || (l.colour.is_some() && (l.warm.is_some() || l.cool.is_some())) {
        0x00
    } else if l.colour.is_some() {
        0xF0
    } else {
        0x0F
    };
    if model.nine {
        message(&[0x31, r, g, b, warm, cool, mode, 0x0F])
    } else {
        message(&[0x31, r, g, b, warm, mode, 0x0F])
    }
}

pub fn power_message(on: bool) -> Vec<u8> {
    message(&[0x71, if on { ON } else { OFF }, 0x0F])
}

/// The light state of a model, from its raw state.
pub fn light_state(model: &Model, s: &Raw) -> State {
    let mut out = State::new();
    out.insert("on".into(), json!(s.on));
    let (warm, cool) = if model.mapped { (s.r, s.g) } else { (s.warm, s.cool) };
    let white = |out: &mut State, level: u8| {
        out.insert("brightness".into(), json!(pct(level)));
        out.insert("mode".into(), json!("white"));
    };
    let colour = |out: &mut State| {
        let ((r, g, b), level) = full(s.r, s.g, s.b);
        out.insert("color".into(), json!(hex(r, g, b)));
        out.insert("brightness".into(), json!(pct(level)));
        out.insert("mode".into(), json!("color"));
    };
    if model.kind.temperatures() {
        out.insert("color_temp_min".into(), json!(MIN_K));
        out.insert("color_temp_max".into(), json!(MAX_K));
    }
    let colour_on = s.r > 0 || s.g > 0 || s.b > 0;
    match model.kind {
        Kind::Dim => white(&mut out, warm),
        Kind::Cct => {
            let (k, level) = temperature(warm, cool);
            out.insert("color_temp".into(), json!(k));
            white(&mut out, level);
        }
        Kind::Rgb => colour(&mut out),
        Kind::Rgbw | Kind::RgbOrWhite => {
            if !colour_on && s.warm > 0 {
                white(&mut out, s.warm)
            } else {
                colour(&mut out)
            }
        }
        Kind::RgbOrCct | Kind::Rgbww => {
            if !colour_on && (s.warm > 0 || s.cool > 0) {
                let (k, level) = temperature(s.warm, s.cool);
                out.insert("color_temp".into(), json!(k));
                white(&mut out, level);
            } else {
                colour(&mut out)
            }
        }
        Kind::Relay => {}
    }
    out
}

/// The levels a `set` asks of a light, from its present state. Colours and whites are written
/// apart: a model that takes both at once gets the other group at zero.
pub fn wanted(model: &Model, s: &Raw, params: &State) -> Result<Option<Levels>> {
    let brightness = params.get("brightness").and_then(Value::as_f64).filter(|b| *b > 0.0);
    let colour = params.get("color").and_then(Value::as_str);
    let kelvin = params.get("color_temp").and_then(Value::as_f64);
    if model.kind == Kind::Relay || (brightness.is_none() && colour.is_none() && kelvin.is_none()) {
        return Ok(None);
    }
    let now = light_state(model, s);
    let level = byte(brightness.or_else(|| now["brightness"].as_f64().filter(|b| *b > 0.0)).unwrap_or(100.0));
    let colours = |c: (u8, u8, u8)| Levels { colour: Some(scaled(c, level)), ..Levels::default() };
    let temperature = |k: i64| {
        let (warm, cool) = whites(k, level);
        Levels { warm: Some(warm), cool: Some(cool), ..Levels::default() }
    };
    if let Some(c) = colour {
        if !model.kind.colours() {
            return Err(Error::Unsupported(format!("{}: no colours", model.name)));
        }
        let (r, g, b) = rgb(c).ok_or_else(|| Error::Invalid(format!("{c}: not a colour")))?;
        return Ok(Some(colours(full(r, g, b).0)));
    }
    if let Some(k) = kelvin {
        if !model.kind.temperatures() {
            return Err(Error::Unsupported(format!("{}: no white temperature", model.name)));
        }
        return Ok(Some(temperature(k.round() as i64)));
    }
    // The brightness alone, in the present mode.
    let in_white = now["mode"] == "white";
    Ok(Some(match model.kind {
        Kind::Dim | Kind::Rgbw | Kind::RgbOrWhite if model.kind == Kind::Dim || in_white => Levels { warm: Some(level), ..Levels::default() },
        Kind::Cct | Kind::RgbOrCct | Kind::Rgbww if model.kind == Kind::Cct || in_white => temperature(now["color_temp"].as_i64().unwrap_or(MIN_K)),
        _ => colours(full(s.r, s.g, s.b).0),
    }))
}

pub struct MagicHome {
    host: String,
    mac: Option<String>,
    model: RefCell<Option<Model>>,
}

fn address(host: &str) -> String {
    if host.contains(':') {
        format!("tcp://{host}")
    } else {
        format!("tcp://{host}:{PORT}")
    }
}

fn model_of(raw: &Raw) -> Result<Model> {
    if NEWER_PROTOCOL.iter().any(|(n, v)| *n == raw.model && raw.version >= *v) {
        return Err(Error::Unsupported(format!("Magic Home model {:#04x} with firmware {}: not handled yet", raw.model, raw.version)));
    }
    MODELS.iter().copied().find(|m| m.num == raw.model).ok_or_else(|| Error::Unsupported(format!("Magic Home model {:#04x}: not handled yet", raw.model)))
}

impl MagicHome {
    fn state(&self) -> Result<Raw> {
        let answer = host::exchange(&address(&self.host), &message(&[0x81, 0x8A, 0x8B]), ReadUntil::Bytes(STATE_LEN), TIMEOUT_MS)?;
        parse(&answer)
    }

    fn model(&self, raw: &Raw) -> Result<Model> {
        if let Some(m) = *self.model.borrow() {
            return Ok(m);
        }
        let m = model_of(raw)?;
        *self.model.borrow_mut() = Some(m);
        Ok(m)
    }

    fn write(&self, data: &[u8]) -> Result<()> {
        host::exchange(&address(&self.host), data, ReadUntil::Bytes(0), TIMEOUT_MS)?;
        host::changed();
        Ok(())
    }

    fn reference(model: &Model) -> &'static str {
        if model.kind == Kind::Relay {
            "plug"
        } else {
            "light"
        }
    }
}

impl Driver for MagicHome {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host = config["host"].as_str().map(str::trim).filter(|h| !h.is_empty()).ok_or_else(|| Error::Invalid("the address of the Magic Home device is required".into()))?;
        let mac = config["device_id"].as_str().map(|m| m.replace([':', '-'], "").to_lowercase()).filter(|m| !m.is_empty());
        Ok(MagicHome { host: host.to_string(), mac, model: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let raw = self.state()?;
        let m = self.model(&raw)?;
        let mut devices = vec![];
        if m.kind == Kind::Relay {
            devices.push(device("plug", "switch.relay", &["switch.relay@1"], m.name));
        } else {
            devices.push(device("light", "light", &["light@1"], m.name));
        }
        if m.kind.colours() {
            devices.push(device("effect", "select", &["generic.select@1"], format!("{} effet", m.name)));
        }
        Ok(Described { model: m.name.into(), firmware: Some(raw.version.to_string()), identity: self.mac.as_ref().map(|mac| format!("magichome-{mac}")), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let raw = self.state()?;
        let m = self.model(&raw)?;
        let mut out = vec![];
        if m.kind == Kind::Relay {
            out.push(("plug".into(), State::from_iter([("on".to_string(), json!(raw.on))])));
        } else {
            out.push(("light".into(), light_state(&m, &raw)));
        }
        if m.kind.colours() {
            let current = EFFECTS.iter().find(|(n, _)| *n == raw.pattern).map(|(_, name)| *name).unwrap_or("");
            let options: Vec<&str> = EFFECTS.iter().map(|(_, name)| *name).collect();
            out.push(("effect".into(), State::from_iter([("value".to_string(), json!(current)), ("options".to_string(), json!(options))])));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let raw = self.state()?;
        let m = self.model(&raw)?;
        match (reference, trait_name, action) {
            (r, "light", "set") | (r, "switch.relay", "set") if r == Self::reference(&m) => {
                let off = params.get("on").and_then(Value::as_bool) == Some(false) || params.get("brightness").and_then(Value::as_f64).is_some_and(|b| b <= 0.0);
                if off {
                    return self.write(&power_message(false));
                }
                let levels = wanted(&m, &raw, params)?;
                let mut data = vec![];
                if params.get("on").and_then(Value::as_bool) == Some(true) || levels.is_some() {
                    data.extend(power_message(true));
                }
                if let Some(l) = levels {
                    data.extend(levels_message(&m, &l));
                }
                if data.is_empty() {
                    return Err(Error::Invalid("nothing to change".into()));
                }
                self.write(&data)
            }
            ("effect", "generic.select", "set") if m.kind.colours() => {
                let name = params.get("value").and_then(Value::as_str).unwrap_or_default();
                let pattern = EFFECTS.iter().find(|(_, n)| n.eq_ignore_ascii_case(name)).map(|(p, _)| *p).ok_or_else(|| Error::Invalid(format!("{name}: no such effect")))?;
                // The speed the device has (a delay from 1, fast, to 31), or a middle one.
                let delay = if (1..=31).contains(&raw.speed) { raw.speed } else { 16 };
                let mut data = power_message(true);
                data.extend(message(&[0x61, pattern, delay, 0x0F]));
                self.write(&data)
            }
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    fn identify(host: &str, announced: Option<&Value>) -> Option<Found> {
        // The answer to the search on UDP: `ip,MAC,model`.
        if let Some(reply) = announced.and_then(|a| a.get("udp")?.get("reply")?.as_str()) {
            let bytes: Vec<u8> = (0..reply.len() / 2).filter_map(|i| u8::from_str_radix(reply.get(i * 2..i * 2 + 2)?, 16).ok()).collect();
            let text = String::from_utf8_lossy(&bytes);
            let mut parts = text.trim().split(',');
            let (_, mac) = (parts.next()?, parts.next()?.to_lowercase());
            if mac.len() == 12 && mac.chars().all(|c| c.is_ascii_hexdigit()) {
                return Some(Found { model: "Magic Home".into(), device_id: Some(mac.clone()), mac: Some(mac), ..Found::default() });
            }
        }
        let answer = host::exchange(&address(host), &message(&[0x81, 0x8A, 0x8B]), ReadUntil::Bytes(STATE_LEN), TIMEOUT_MS).ok()?;
        let raw = parse(&answer).ok()?;
        let model = model_of(&raw).ok()?;
        Some(Found { model: format!("Magic Home {}", model.name), ..Found::default() })
    }
}

module!(MagicHome);
