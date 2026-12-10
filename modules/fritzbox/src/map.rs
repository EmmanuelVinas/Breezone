//! The Smart Home devices of a FRITZ!Box as Breezone devices, from `getdevicelistinfos`: each
//! `<device>` says what it can do by its `functionbitmask`, and gives its values in elements of
//! its own (`switch`, `powermeter`, `hkr`, `levelcontrol`…). Groups and templates are left out.

use breezone_module_sdk::{device, json, DeviceInfo, Map, State, Value};

pub const LIGHTBULB: u32 = 1 << 2;
pub const ALARM: u32 = 1 << 4;
pub const THERMOSTAT: u32 = 1 << 6;
pub const POWER_METER: u32 = 1 << 7;
pub const TEMPERATURE: u32 = 1 << 8;
pub const SWITCH: u32 = 1 << 9;
pub const LEVEL: u32 = 1 << 16;
pub const COLOR: u32 = 1 << 17;
pub const BLIND: u32 = 1 << 18;
pub const HUMIDITY: u32 = 1 << 20;

/// A thermostat set off (`tsoll`), and on at its most.
pub const HKR_OFF: i64 = 253;
pub const HKR_ON: i64 = 254;
/// The setpoints a thermostat takes, in half degrees (8 to 28 °C).
pub const HKR_MIN: i64 = 16;
pub const HKR_MAX: i64 = 56;

/// The colour temperatures of the FRITZ!DECT 500 (the box takes only these).
pub const COLOR_TEMPS: [i64; 9] = [2700, 3000, 3400, 3800, 4200, 4700, 5300, 5900, 6500];

/// What a device is in Breezone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Thermostat,
    Blind,
    Light,
    Switch,
    Contact,
    Sensor,
}

/// `current_mode`, hue, saturation, temperature of a bulb.
pub type Color = (String, Option<i64>, Option<i64>, Option<i64>);

/// A device of the box, as read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dev {
    pub ain: String,
    pub name: String,
    pub product: String,
    pub firmware: String,
    pub bits: u32,
    pub present: bool,
    pub switch_on: Option<bool>,
    pub power_mw: Option<f64>,
    pub energy_wh: Option<f64>,
    pub voltage_mv: Option<f64>,
    pub celsius: Option<f64>,
    pub humidity: Option<i64>,
    pub battery: Option<i64>,
    /// `tist`, `tsoll`, `komfort` (half degrees, 253 off, 254 on).
    pub hkr: Option<(Option<i64>, Option<i64>, Option<i64>)>,
    pub alert: Option<bool>,
    pub level: Option<i64>,
    pub light_on: Option<bool>,
    /// `current_mode` (1 colour, 4 white), hue (0–359), saturation (0–255), temperature (K).
    pub color: Option<Color>,
    /// The bulb takes any hue and saturation (`fullcolorsupport`), not only those of its list.
    pub full_color: bool,
}

impl Dev {
    pub fn has(&self, bit: u32) -> bool {
        self.bits & bit != 0
    }

    /// What it is, by what it can do first; `None`: nothing Breezone shows (a repeater, a button).
    pub fn role(&self) -> Option<Role> {
        Some(if self.has(THERMOSTAT) {
            Role::Thermostat
        } else if self.has(BLIND) {
            Role::Blind
        } else if self.has(LIGHTBULB) {
            Role::Light
        } else if self.has(SWITCH) {
            Role::Switch
        } else if self.has(ALARM) {
            Role::Contact
        } else if self.has(TEMPERATURE) || self.has(HUMIDITY) {
            Role::Sensor
        } else {
            return None;
        })
    }

    pub fn traits(&self) -> Vec<&'static str> {
        match self.role() {
            Some(Role::Thermostat) => vec!["climate.zone@1"],
            Some(Role::Blind) => vec!["cover.position@1"],
            Some(Role::Light) => vec!["light@1"],
            Some(Role::Switch) => {
                let mut t = vec!["switch.relay@1"];
                if self.has(POWER_METER) {
                    t.extend(["energy.power@1", "energy.meter@1"]);
                }
                if self.has(TEMPERATURE) {
                    t.push("environment.sensor@1");
                }
                t
            }
            Some(Role::Contact) => vec!["sensor.contact@1"],
            Some(Role::Sensor) => vec!["environment.sensor@1"],
            None => vec![],
        }
    }

    pub fn info(&self) -> Option<DeviceInfo> {
        let kind = match self.role()? {
            Role::Thermostat => "climate.zone",
            Role::Blind => "shutter",
            Role::Light => "light",
            Role::Switch => "switch.relay",
            Role::Contact | Role::Sensor => "sensor",
        };
        let name = if self.name.is_empty() { self.product.clone() } else { self.name.clone() };
        Some(device(self.ain.clone(), kind, &self.traits(), name))
    }

    /// Its values now; `None` when it is not there (out of range, no battery).
    pub fn state(&self) -> Option<State> {
        if !self.present {
            return None;
        }
        let mut s = Map::new();
        let mut put = |k: &str, v: Value| {
            s.insert(k.to_string(), v);
        };
        let round1 = |v: f64| (v * 10.0).round() / 10.0;
        match self.role()? {
            Role::Thermostat => {
                let (tist, tsoll, _) = self.hkr.unwrap_or_default();
                put("on", json!(tsoll != Some(HKR_OFF)));
                put("mode", json!(if tsoll == Some(HKR_OFF) { "stop" } else { "heating" }));
                // Heating asked: on at its most, or the room under the setpoint.
                let demand = match (tist, tsoll) {
                    (_, Some(HKR_ON)) => true,
                    (Some(t), Some(s)) if (HKR_MIN..=HKR_MAX).contains(&s) && t > 0 && t < HKR_OFF => t < s,
                    _ => false,
                };
                put("demand", json!(demand));
                if let Some(t) = tist.filter(|t| *t > 0 && *t < HKR_OFF) {
                    put("room_temp", json!(t as f64 / 2.0));
                } else if let Some(c) = self.celsius {
                    put("room_temp", json!(c));
                }
                if let Some(t) = tsoll.filter(|t| (HKR_MIN..=HKR_MAX).contains(t)) {
                    put("setpoint", json!(t as f64 / 2.0));
                }
                if let Some(h) = self.humidity {
                    put("humidity", json!(h));
                }
                if let Some(b) = self.battery {
                    put("battery", json!(b));
                }
            }
            Role::Blind => {
                if let Some(l) = self.level {
                    put("position", json!(100 - l.clamp(0, 100)));
                }
                put("stoppable", json!(true));
            }
            Role::Light => {
                put("on", json!(self.light_on.or(self.switch_on).unwrap_or(false)));
                if let Some(l) = self.level.filter(|_| self.has(LEVEL)) {
                    put("brightness", json!(l.clamp(0, 100)));
                }
                if let Some((mode, hue, sat, temp)) = &self.color {
                    put("color_temp_min", json!(COLOR_TEMPS[0]));
                    put("color_temp_max", json!(COLOR_TEMPS[COLOR_TEMPS.len() - 1]));
                    if mode == "1" {
                        put("mode", json!("color"));
                        if let (Some(h), Some(sa)) = (hue, sat) {
                            put("color", json!(hsv_hex(*h as f64, *sa as f64 / 255.0)));
                        }
                    } else {
                        put("mode", json!("white"));
                        if let Some(t) = temp.filter(|t| *t > 0) {
                            put("color_temp", json!(t));
                        }
                    }
                }
            }
            Role::Switch => {
                put("on", json!(self.switch_on.unwrap_or(false)));
                if self.has(POWER_METER) {
                    if let Some(p) = self.power_mw {
                        put("power", json!(round1(p / 1000.0)));
                        if let Some(v) = self.voltage_mv.filter(|v| *v > 0.0) {
                            put("voltage", json!(round1(v / 1000.0)));
                            put("current", json!((p / v * 1000.0).round() / 1000.0));
                        }
                    }
                    if let Some(e) = self.energy_wh {
                        put("energy_in", json!((e / 10.0).round() / 100.0));
                    }
                }
                if let Some(c) = self.celsius.filter(|_| self.has(TEMPERATURE)) {
                    put("temperature", json!(c));
                }
            }
            Role::Contact => {
                put("open", json!(self.alert.unwrap_or(false)));
                if let Some(b) = self.battery {
                    put("battery", json!(b));
                }
            }
            Role::Sensor => {
                if let Some(c) = self.celsius {
                    put("temperature", json!(c));
                }
                if let Some(h) = self.humidity {
                    put("humidity", json!(h));
                }
                if let Some(b) = self.battery {
                    put("battery", json!(b));
                }
            }
        }
        Some(s)
    }
}

/// The devices of a `getdevicelistinfos` answer (its `<device>` elements only: no groups).
pub fn devices(xml: &str) -> Option<Vec<Dev>> {
    let doc = roxmltree::Document::parse(xml).ok()?;
    let root = doc.root_element();
    if !root.has_tag_name("devicelist") {
        return None;
    }
    Some(root.children().filter(|n| n.has_tag_name("device")).filter_map(|n| parse(&n)).collect())
}

fn child<'a, 'i>(parent: &roxmltree::Node<'a, 'i>, tag: &str) -> Option<roxmltree::Node<'a, 'i>> {
    parent.children().find(|c| c.has_tag_name(tag))
}

fn parse(n: &roxmltree::Node) -> Option<Dev> {
    let text = |parent: &roxmltree::Node, tag: &str| child(parent, tag).and_then(|c| c.text()).map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    let int = |parent: &roxmltree::Node, tag: &str| text(parent, tag).and_then(|t| t.parse::<i64>().ok());
    let num = |parent: &roxmltree::Node, tag: &str| text(parent, tag).and_then(|t| t.parse::<f64>().ok());
    let flag = |parent: &roxmltree::Node, tag: &str| int(parent, tag).map(|v| v == 1);
    let ain = n.attribute("identifier")?.trim().to_string();
    if ain.starts_with("tmp") || ain.starts_with("grp") || ain.starts_with("trg") {
        return None;
    }
    let mut d = Dev {
        ain,
        name: text(n, "name").unwrap_or_default(),
        product: n.attribute("productname").unwrap_or_default().to_string(),
        firmware: n.attribute("fwversion").unwrap_or_default().to_string(),
        bits: n.attribute("functionbitmask").and_then(|b| b.parse().ok()).unwrap_or(0),
        present: flag(n, "present").unwrap_or(false),
        battery: int(n, "battery"),
        ..Dev::default()
    };
    if let Some(s) = child(n, "switch") {
        d.switch_on = flag(&s, "state");
    }
    if let Some(s) = child(n, "simpleonoff") {
        d.light_on = flag(&s, "state");
        d.switch_on = d.switch_on.or(d.light_on);
    }
    if let Some(p) = child(n, "powermeter") {
        (d.power_mw, d.energy_wh, d.voltage_mv) = (num(&p, "power"), num(&p, "energy"), num(&p, "voltage"));
    }
    if let Some(t) = child(n, "temperature") {
        // Already with the offset set on the box.
        d.celsius = int(&t, "celsius").map(|c| c as f64 / 10.0);
    }
    if let Some(h) = child(n, "humidity") {
        d.humidity = int(&h, "rel_humidity");
    }
    if let Some(h) = child(n, "hkr") {
        d.hkr = Some((int(&h, "tist"), int(&h, "tsoll"), int(&h, "komfort")));
        d.battery = d.battery.or(int(&h, "battery"));
    }
    if let Some(a) = child(n, "alert") {
        d.alert = flag(&a, "state");
    }
    if let Some(l) = child(n, "levelcontrol") {
        d.level = int(&l, "levelpercentage");
    }
    if let Some(c) = child(n, "colorcontrol") {
        d.full_color = c.attribute("fullcolorsupport") == Some("1");
        let mode = c.attribute("current_mode").unwrap_or_default().to_string();
        d.color = Some((mode, int(&c, "hue"), int(&c, "saturation"), int(&c, "temperature")));
    }
    Some(d)
}

/// The hues and saturations a bulb takes when it is not `fullcolorsupport` (`getcolordefaults`).
pub fn color_defaults(xml: &str) -> Vec<(i64, i64)> {
    let Ok(doc) = roxmltree::Document::parse(xml) else { return vec![] };
    doc.descendants().filter(|n| n.has_tag_name("color")).filter_map(|n| Some((n.attribute("hue")?.parse().ok()?, n.attribute("sat")?.parse().ok()?))).collect()
}

/// `#rrggbb` of a hue (degrees) and a saturation (0–1), at full value.
pub fn hsv_hex(hue: f64, sat: f64) -> String {
    let h = hue.rem_euclid(360.0) / 60.0;
    let c = sat.clamp(0.0, 1.0);
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = 1.0 - c;
    let byte = |v: f64| ((v + m) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b))
}

/// The hue (degrees) and saturation (0–255) of `#rrggbb`.
pub fn hex_hs(hex: &str) -> Option<(i64, i64)> {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    let ch = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok().map(|v| v as f64 / 255.0);
    let (r, g, b) = (ch(0)?, ch(2)?, ch(4)?);
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    let hue = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let sat = if max == 0.0 { 0.0 } else { d / max };
    Some((hue.round() as i64 % 360, (sat * 255.0).round() as i64))
}

/// Of `choices`, the hue and saturation nearest to the one asked.
pub fn nearest(choices: &[(i64, i64)], hue: i64, sat: i64) -> Option<(i64, i64)> {
    choices.iter().copied().min_by_key(|(h, s)| {
        let dh = (h - hue).rem_euclid(360).min((hue - h).rem_euclid(360));
        dh * dh * 4 + (s - sat) * (s - sat)
    })
}
