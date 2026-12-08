//! What Breezone makes of the nodes of a Matter server. A node holds its attributes under
//! `endpoint/cluster/attribute`; each endpoint that does something becomes a device.

use breezone_module_sdk::{json, DeviceInfo, State, Value};

const ON_OFF: u32 = 6;
const LEVEL: u32 = 8;
const DESCRIPTOR: u32 = 29;
const BASIC: u32 = 40;
const POWER_SOURCE: u32 = 47;
const BRIDGED: u32 = 57;
pub const SWITCH: u32 = 59;
const BOOLEAN: u32 = 69;
const ELECTRICAL_POWER: u32 = 144;
const ELECTRICAL_ENERGY: u32 = 145;
const DOOR_LOCK: u32 = 257;
const COVER: u32 = 258;
const THERMOSTAT: u32 = 513;
const COLOR: u32 = 768;
const ILLUMINANCE: u32 = 1024;
const TEMPERATURE: u32 = 1026;
const PRESSURE: u32 = 1027;
const HUMIDITY: u32 = 1029;
const OCCUPANCY: u32 = 1030;
const CO2: u32 = 1037;

/// Device types of lights; anything else with on/off is a relay.
const LIGHTS: [u64; 4] = [256, 257, 268, 269];
const CONTACT_SENSOR: u64 = 21;
const LEAK_DETECTOR: u64 = 67;
/// Root node, OTA, power source, aggregator, bridged node: they are not devices of their own.
const PLUMBING: [u64; 6] = [14, 17, 18, 19, 20, 22];
/// Bits of the colour capabilities.
const HUE_SATURATION: u64 = 1;
const XY: u64 = 8;

#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub reference: String,
    pub node: u64,
    pub endpoint: u32,
    pub name: String,
    pub kind: &'static str,
    pub traits: Vec<&'static str>,
    pub state: State,
}

impl Device {
    pub fn info(&self) -> DeviceInfo {
        breezone_module_sdk::device(self.reference.clone(), self.kind, &self.traits, self.name.clone())
    }
}

struct Endpoint<'a> {
    node: &'a Value,
    id: u32,
}

impl Endpoint<'_> {
    fn get(&self, cluster: u32, attribute: u32) -> Option<&Value> {
        self.node["attributes"].get(format!("{}/{cluster}/{attribute}", self.id)).filter(|v| !v.is_null())
    }

    fn number(&self, cluster: u32, attribute: u32) -> Option<f64> {
        self.get(cluster, attribute).and_then(Value::as_f64)
    }

    fn has(&self, cluster: u32) -> bool {
        let prefix = format!("{}/{cluster}/", self.id);
        self.node["attributes"].as_object().is_some_and(|a| a.keys().any(|k| k.starts_with(&prefix)))
    }

    fn types(&self) -> Vec<u64> {
        self.get(DESCRIPTOR, 0).and_then(Value::as_array).into_iter().flatten().filter_map(|t| t["0"].as_u64()).collect()
    }
}

fn text<'a>(endpoint: &'a Endpoint, cluster: u32, attribute: u32) -> Option<&'a str> {
    endpoint.get(cluster, attribute).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}

/// The name the user gave it, else the product name.
fn name_of(node: &Value, endpoint: &Endpoint) -> String {
    let root = Endpoint { node, id: 0 };
    text(endpoint, BRIDGED, 5)
        .or_else(|| text(endpoint, BRIDGED, 3))
        .or_else(|| text(&root, BASIC, 5))
        .or_else(|| text(&root, BASIC, 3))
        .map(str::to_string)
        .unwrap_or_else(|| format!("Matter {}", node["node_id"]))
}

fn endpoints(node: &Value) -> Vec<u32> {
    let mut ids: Vec<u32> = node["attributes"].as_object().into_iter().flat_map(|a| a.keys()).filter_map(|k| k.split('/').next()?.parse().ok()).collect();
    ids.sort_unstable();
    ids.dedup();
    ids.retain(|id| *id != 0);
    ids
}

/// The switch endpoints that make one remote: those of a bridged device are alone, the others of a node go together.
pub fn buttons(node: &Value, endpoint: u32) -> Vec<u32> {
    let bridged = |id: u32| Endpoint { node, id }.has(BRIDGED);
    if bridged(endpoint) {
        return vec![endpoint];
    }
    endpoints(node).into_iter().filter(|id| !bridged(*id) && Endpoint { node, id: *id }.has(SWITCH)).collect()
}

/// Feature of a switch: it counts presses, so a release alone says nothing.
pub fn counts_presses(node: &Value, endpoint: u32) -> bool {
    Endpoint { node, id: endpoint }.get(SWITCH, 65532).and_then(Value::as_u64).is_some_and(|f| f & 16 != 0)
}

pub fn devices_of(node: &Value) -> Vec<Device> {
    let Some(id) = node["node_id"].as_u64() else { return vec![] };
    let mut devices: Vec<Device> = endpoints(node).into_iter().filter_map(|e| device(node, id, e)).collect();
    // Several devices under one name are told apart by their endpoint.
    let names: Vec<String> = devices.iter().map(|d| d.name.clone()).collect();
    for d in &mut devices {
        if names.iter().filter(|n| **n == d.name).count() > 1 {
            d.name = format!("{} · {}", d.name, d.endpoint);
        }
    }
    devices
}

fn device(node: &Value, node_id: u64, id: u32) -> Option<Device> {
    let e = Endpoint { node, id };
    let types = e.types();
    if e.has(SWITCH) && buttons(node, id).first() != Some(&id) {
        return None;
    }
    let mut traits: Vec<&'static str> = vec![];
    let mut s = State::new();
    let mut set = |t: &'static str, field: &str, value: Value| {
        if !traits.contains(&t) {
            traits.push(t);
        }
        s.insert(field.into(), value);
    };

    if let Some(on) = e.get(ON_OFF, 0).and_then(Value::as_bool) {
        if types.iter().any(|t| LIGHTS.contains(t)) {
            set("light@1", "on", json!(on));
            if let Some(level) = e.number(LEVEL, 0) {
                set("light@1", "brightness", json!(((level / 254.0 * 100.0).round() as i64).clamp(0, 100)));
            }
            if let Some(mireds) = e.number(COLOR, 7).filter(|m| *m > 0.0) {
                set("light@1", "color_temp", json!(kelvin(mireds)));
                if let (Some(low), Some(high)) = (e.number(COLOR, 16395).filter(|m| *m > 0.0), e.number(COLOR, 16396).filter(|m| *m > 0.0)) {
                    set("light@1", "color_temp_min", json!(kelvin(high)));
                    set("light@1", "color_temp_max", json!(kelvin(low)));
                }
            }
            if let Some(color) = color(&e) {
                set("light@1", "color", json!(color));
                // Colour mode 2 is the white temperature.
                set("light@1", "mode", json!(if e.number(COLOR, 8) == Some(2.0) { "white" } else { "color" }));
            }
        } else {
            set("switch.relay@1", "on", json!(on));
        }
    }
    if let Some(closed) = e.number(COVER, 14) {
        set("cover.position@1", "position", json!((100.0 - closed / 100.0).round().clamp(0.0, 100.0) as i64));
        set("cover.position@1", "stoppable", json!(true));
    }
    if let Some(milliwatts) = e.number(ELECTRICAL_POWER, 8) {
        set("energy.power@1", "power", json!(milliwatts / 1000.0));
    }
    if let Some(milliwatt_hours) = e.get(ELECTRICAL_ENERGY, 1).and_then(|v| v["0"].as_f64()) {
        set("energy.meter@1", "energy_in", json!(milliwatt_hours / 1_000_000.0));
    }
    if let Some(v) = e.number(TEMPERATURE, 0).or_else(|| e.number(THERMOSTAT, 0)) {
        set("environment.sensor@1", "temperature", json!(v / 100.0));
    }
    if let Some(v) = e.number(HUMIDITY, 0) {
        set("environment.sensor@1", "humidity", json!(v / 100.0));
    }
    if let Some(v) = e.number(PRESSURE, 0) {
        // Tenths of kPa, which are hPa.
        set("environment.sensor@1", "pressure", json!(v));
    }
    if let Some(v) = e.number(ILLUMINANCE, 0).filter(|v| *v > 0.0) {
        set("environment.sensor@1", "illuminance", json!(10f64.powf((v - 1.0) / 10000.0).round()));
    }
    if let Some(v) = e.number(CO2, 0) {
        set("environment.sensor@1", "co2", json!(v));
    }
    if let Some(bits) = e.number(OCCUPANCY, 0) {
        let occupied = bits as u64 & 1 != 0;
        // Sensor type 0 is a passive infrared one: it sees movement.
        if e.number(OCCUPANCY, 1) == Some(0.0) {
            set("sensor.motion@1", "motion", json!(occupied));
        } else {
            set("sensor.presence@1", "presence", json!(occupied));
        }
    }
    if let Some(v) = e.get(BOOLEAN, 0).and_then(Value::as_bool) {
        if types.contains(&CONTACT_SENSOR) {
            // True when the contact is closed.
            set("sensor.contact@1", "open", json!(!v));
        } else if types.contains(&LEAK_DETECTOR) {
            set("sensor.leak@1", "leak", json!(v));
        } else {
            set("generic.sensor@1", "text", json!(if v { "Oui" } else { "Non" }));
        }
    }
    if e.has(SWITCH) {
        set("button@1", "buttons", json!(buttons(node, id).len()));
    }
    // A lock is only shown: opening a door asks for more than a switch.
    if let Some(v) = e.number(DOOR_LOCK, 0) {
        set("generic.sensor@1", "text", json!(if v == 1.0 { "Verrouillée" } else { "Déverrouillée" }));
    }
    if traits.is_empty() {
        if types.is_empty() || types.iter().all(|t| PLUMBING.contains(t)) {
            return None;
        }
        // Listed among the others, so that the user sees it was paired.
        traits.push("generic.sensor@1");
        s.insert("text".into(), json!("Pas encore pris en charge"));
    }
    if traits.iter().any(|t| t.starts_with("sensor.") || t.starts_with("environment.")) {
        // Half percents, on the endpoint or on the node.
        if let Some(v) = e.number(POWER_SOURCE, 12).or_else(|| Endpoint { node, id: 0 }.number(POWER_SOURCE, 12)) {
            s.insert("battery".into(), json!((v / 2.0).clamp(0.0, 100.0)));
        }
    }
    let has = |t: &str| traits.iter().any(|x| x.starts_with(t));
    let kind = if has("light") {
        "light"
    } else if has("cover.") {
        "shutter"
    } else if has("switch.") {
        "switch.relay"
    } else if has("sensor.") || has("environment.") {
        "sensor"
    } else if has("button") {
        "remote"
    } else {
        "other"
    };
    Some(Device { reference: format!("{node_id}/{id}"), node: node_id, endpoint: id, name: name_of(node, &e), kind, traits, state: s })
}

fn kelvin(mireds: f64) -> i64 {
    (1_000_000.0 / mireds / 10.0).round() as i64 * 10
}

/// The colour as `#rrggbb`, at full brightness.
fn color(e: &Endpoint) -> Option<String> {
    let capabilities = e.get(COLOR, 16394).and_then(Value::as_u64)?;
    let rgb = if capabilities & HUE_SATURATION != 0 {
        let (h, s) = (e.number(COLOR, 0)? / 254.0 * 6.0, e.number(COLOR, 1)? / 254.0);
        let channel = |n: f64| {
            let k = (n + h) % 6.0;
            1.0 - s * k.min(4.0 - k).clamp(0.0, 1.0)
        };
        [channel(5.0), channel(3.0), channel(1.0)]
    } else if capabilities & XY != 0 {
        let (x, y) = (e.number(COLOR, 3)? / 65536.0, e.number(COLOR, 4)?.max(1.0) / 65536.0);
        let (big_x, big_z) = (x / y, (1.0 - x - y) / y);
        let linear = [3.2406 * big_x - 1.5372 - 0.4986 * big_z, -0.9689 * big_x + 1.8758 + 0.0415 * big_z, 0.0557 * big_x - 0.2040 + 1.0570 * big_z];
        let max = linear.iter().cloned().fold(1e-6, f64::max);
        linear.map(|c| {
            let c = (c / max).clamp(0.0, 1.0);
            if c <= 0.0031308 {
                12.92 * c
            } else {
                1.055 * c.powf(1.0 / 2.4) - 0.055
            }
        })
    } else {
        return None;
    };
    let [r, g, b] = rgb.map(|c| (c * 255.0).round() as u8);
    Some(format!("#{r:02x}{g:02x}{b:02x}"))
}

/// A command of a cluster: cluster, name, payload.
pub type Command = (u32, &'static str, Value);

fn with_options(mut payload: Value) -> Value {
    payload["optionsMask"] = json!({});
    payload["optionsOverride"] = json!({});
    payload
}

/// The commands an action makes, in order; `None` when the device cannot do it.
pub fn commands(node: &Value, device: &Device, trait_name: &str, action: &str, params: &State) -> Option<Vec<Command>> {
    if !device.traits.iter().any(|t| t.split('@').next() == Some(trait_name)) {
        return None;
    }
    let e = Endpoint { node, id: device.endpoint };
    let on = params.get("on").and_then(Value::as_bool);
    let switch = |on: bool| (ON_OFF, if on { "on" } else { "off" }, json!({}));
    match (trait_name, action) {
        ("switch.relay", "set") => Some(vec![switch(on?)]),
        ("light", "set") => {
            if on == Some(false) {
                return Some(vec![switch(false)]);
            }
            // Tenths of a second.
            let time = params.get("transition_ms").and_then(Value::as_u64).unwrap_or(0) / 100;
            let mut commands = vec![];
            match params.get("brightness").and_then(Value::as_f64) {
                Some(b) => {
                    let level = (b / 100.0 * 254.0).round().clamp(1.0, 254.0) as u64;
                    commands.push((LEVEL, "moveToLevelWithOnOff", with_options(json!({"level": level, "transitionTime": time}))));
                }
                None if on == Some(true) => commands.push(switch(true)),
                None => {}
            }
            if let Some(k) = params.get("color_temp").and_then(Value::as_f64).filter(|k| *k > 0.0) {
                let mireds = (1_000_000.0 / k).round() as u64;
                commands.push((COLOR, "moveToColorTemperature", with_options(json!({"colorTemperatureMireds": mireds, "transitionTime": time}))));
            }
            if let Some(color) = params.get("color").and_then(Value::as_str) {
                let rgb = rgb(color)?;
                let capabilities = e.get(COLOR, 16394).and_then(Value::as_u64)?;
                if capabilities & HUE_SATURATION != 0 {
                    let (hue, saturation) = hue_saturation(rgb);
                    commands.push((COLOR, "moveToHueAndSaturation", with_options(json!({"hue": hue, "saturation": saturation, "transitionTime": time}))));
                } else if capabilities & XY != 0 {
                    let (x, y) = xy(rgb);
                    commands.push((COLOR, "moveToColor", with_options(json!({"colorX": x, "colorY": y, "transitionTime": time}))));
                } else {
                    return None;
                }
            }
            Some(commands)
        }
        ("cover.position", "set") => {
            let position = params.get("position").and_then(Value::as_f64)?.clamp(0.0, 100.0);
            Some(vec![(COVER, "goToLiftPercentage", json!({"liftPercent100thsValue": ((100.0 - position) * 100.0).round() as u64}))])
        }
        ("cover.position", "stop") => Some(vec![(COVER, "stopMotion", json!({}))]),
        _ => None,
    }
}

fn rgb(color: &str) -> Option<[f64; 3]> {
    let hex = color.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii())?;
    let channel = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok().map(|v| f64::from(v) / 255.0);
    Some([channel(0)?, channel(2)?, channel(4)?])
}

fn hue_saturation([r, g, b]: [f64; 3]) -> (u64, u64) {
    let max = r.max(g).max(b);
    let delta = max - r.min(g).min(b);
    let hue = if delta == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / delta).rem_euclid(6.0)
    } else if max == g {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    let saturation = if max == 0.0 { 0.0 } else { delta / max };
    ((hue / 6.0 * 254.0).round() as u64, (saturation * 254.0).round() as u64)
}

fn xy(color: [f64; 3]) -> (u64, u64) {
    let [r, g, b] = color.map(|c| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) });
    let x = 0.4124 * r + 0.3576 * g + 0.1805 * b;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = 0.0193 * r + 0.1192 * g + 0.9505 * b;
    let sum = (x + y + z).max(1e-6);
    ((x / sum * 65536.0).round() as u64, (y / sum * 65536.0).round() as u64)
}
