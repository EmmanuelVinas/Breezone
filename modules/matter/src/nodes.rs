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
/// Smoke and CO alarm: its attribute 1 says whether it smells smoke (0 normal, 1 warning, 2 critical).
const SMOKE_CO_ALARM: u32 = 92;
const ELECTRICAL_POWER: u32 = 144;
const ELECTRICAL_ENERGY: u32 = 145;
const DOOR_LOCK: u32 = 257;
const COVER: u32 = 258;
const THERMOSTAT: u32 = 513;
/// Fan control: mode (0), its sequence (1), percent asked (2) and turning (3), rocking supported
/// (7) and set (8), airflow direction (11).
const FAN: u32 = 514;
const FAN_MODE: u32 = 0;
const FAN_SEQUENCE: u32 = 1;
const FAN_PERCENT_SETTING: u32 = 2;
const FAN_PERCENT_CURRENT: u32 = 3;
const FAN_ROCK_SUPPORT: u32 = 7;
const FAN_ROCK_SETTING: u32 = 8;
const FAN_DIRECTION: u32 = 11;
/// `FanMode` values and their names in Breezone (4, "on", and 0, "off", are not presets).
const FAN_MODES: [(u64, &str); 5] = [(1, "Faible"), (2, "Moyen"), (3, "Fort"), (5, "Auto"), (6, "Intelligent")];
/// The modes each `FanModeSequence` offers.
const FAN_SEQUENCES: [&[u64]; 6] = [&[1, 2, 3], &[1, 3], &[1, 2, 3, 5], &[1, 3, 5], &[3, 5], &[3]];
/// Lock state of a door lock (attribute 0): 0 not fully locked, 1 locked, 2 unlocked, 3 unlatched.
const LOCK_STATE: u32 = 0;
/// Feature of a door lock that can also pull the latch (unbolt): it opens the door.
const UNBOLT: u64 = 1 << 12;
const COLOR: u32 = 768;
/// Attributes of the thermostat: centidegrees for the temperatures.
const LOCAL_TEMPERATURE: u32 = 0;
const PI_COOLING_DEMAND: u32 = 7;
const PI_HEATING_DEMAND: u32 = 8;
const COOLING_SETPOINT: u32 = 17;
const HEATING_SETPOINT: u32 = 18;
const MIN_HEAT_SETPOINT: u32 = 21;
const MAX_HEAT_SETPOINT: u32 = 22;
const MIN_COOL_SETPOINT: u32 = 23;
const MAX_COOL_SETPOINT: u32 = 24;
const SYSTEM_MODE: u32 = 28;
const RUNNING_STATE: u32 = 41;
/// `SystemMode` of Matter and Breezone's modes (6: precooling, 9: sleep have none).
const MODES: [(u64, &str); 7] = [(0, "stop"), (1, "auto"), (3, "cooling"), (4, "heating"), (5, "aux_heating"), (7, "fan"), (8, "dry")];
const ILLUMINANCE: u32 = 1024;
const TEMPERATURE: u32 = 1026;
const PRESSURE: u32 = 1027;
const HUMIDITY: u32 = 1029;
const OCCUPANCY: u32 = 1030;
const CO2: u32 = 1037;

/// Device types of lights; anything else with on/off is a relay.
const LIGHTS: [u64; 4] = [256, 257, 268, 269];
/// Fan and air purifier: their on/off goes with the fan.
const FANS: [u64; 2] = [43, 45];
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

    let thermostat = e.number(THERMOSTAT, HEATING_SETPOINT).is_some() || e.number(THERMOSTAT, COOLING_SETPOINT).is_some();
    // The fan of a thermostat is its own business: only a fan or an air purifier is one.
    let fan = !thermostat && e.number(FAN, FAN_MODE).is_some() && (types.is_empty() || types.iter().any(|t| FANS.contains(t)));
    if fan {
        let mode = e.number(FAN, FAN_MODE).map_or(0, |m| m as u64);
        let percent = e.number(FAN, FAN_PERCENT_CURRENT).or_else(|| e.number(FAN, FAN_PERCENT_SETTING));
        let on = e.get(ON_OFF, 0).and_then(Value::as_bool).unwrap_or(true) && (mode != 0 || percent.is_some_and(|p| p > 0.0));
        set("fan@1", "on", json!(on));
        if let Some(p) = percent {
            set("fan@1", "speed", json!((p.round() as i64).clamp(0, 100)));
        }
        let presets = fan_presets(&e);
        if !presets.is_empty() {
            set("fan@1", "presets", json!(presets));
            if let Some((_, name)) = FAN_MODES.iter().find(|(v, _)| *v == mode) {
                set("fan@1", "preset", json!(name));
            }
        }
        if e.number(FAN, FAN_ROCK_SUPPORT).is_some_and(|r| r > 0.0) {
            set("fan@1", "oscillating", json!(e.number(FAN, FAN_ROCK_SETTING).is_some_and(|r| r > 0.0)));
        }
        if let Some(d) = e.number(FAN, FAN_DIRECTION) {
            set("fan@1", "direction", json!(if d == 1.0 { "reverse" } else { "forward" }));
        }
    } else if let Some(on) = e.get(ON_OFF, 0).and_then(Value::as_bool) {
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
    if thermostat {
        let mode = e.number(THERMOSTAT, SYSTEM_MODE).map(|m| m as u64);
        let on = mode != Some(0);
        let degrees = |attribute: u32| e.number(THERMOSTAT, attribute).map(|v| v / 100.0);
        let (room, heat, cool) = (degrees(LOCAL_TEMPERATURE), degrees(HEATING_SETPOINT), degrees(COOLING_SETPOINT));
        set("climate.zone@1", "on", json!(on));
        let setpoint = if matches!(mode, Some(3 | 6)) { cool.or(heat) } else { heat.or(cool) };
        for (field, v) in [("room_temp", room), ("setpoint", setpoint), ("heat_setpoint", heat), ("cool_setpoint", cool)] {
            if let Some(v) = v {
                set("climate.zone@1", field, json!(v));
            }
        }
        if let Some((_, m)) = mode.and_then(|m| MODES.iter().find(|(v, _)| *v == m)) {
            set("climate.zone@1", "mode", json!(m));
        }
        // Bits 0 and 1 of the running state: heating, cooling.
        let demand = match (e.number(THERMOSTAT, RUNNING_STATE), e.number(THERMOSTAT, PI_HEATING_DEMAND), e.number(THERMOSTAT, PI_COOLING_DEMAND)) {
            (Some(bits), ..) => bits as u64 & 3 != 0,
            (None, heating, cooling) if heating.is_some() || cooling.is_some() => heating.unwrap_or(0.0) > 0.0 || cooling.unwrap_or(0.0) > 0.0,
            _ => on && matches!((room, setpoint), (Some(r), Some(sp)) if r < sp),
        };
        set("climate.zone@1", "demand", json!(demand));
    }
    if let Some(v) = e.number(TEMPERATURE, 0).or_else(|| e.number(THERMOSTAT, 0).filter(|_| !thermostat)) {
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
            set("generic.sensor@1", "code", json!(if v { "yes" } else { "no" }));
        }
    }
    if let Some(v) = e.number(SMOKE_CO_ALARM, 1) {
        set("sensor.smoke@1", "smoke", json!(v > 0.0));
    }
    if e.has(SWITCH) {
        set("button@1", "buttons", json!(buttons(node, id).len()));
    }
    if e.has(DOOR_LOCK) {
        // Null while it moves, or when it does not know.
        let status = match e.number(DOOR_LOCK, LOCK_STATE).map(|v| v as u64) {
            Some(1) => Some("locked"),
            Some(2) => Some("unlocked"),
            Some(3) => Some("open"),
            Some(0) => Some("jammed"),
            _ => None,
        };
        set("lock@1", "locked", json!(status == Some("locked")));
        if let Some(st) = status {
            set("lock@1", "status", json!(st));
        }
        set("lock@1", "openable", json!(e.number(DOOR_LOCK, 65532).is_some_and(|f| f as u64 & UNBOLT != 0)));
    }
    if traits.is_empty() {
        if types.is_empty() || types.iter().all(|t| PLUMBING.contains(t)) {
            return None;
        }
        // Listed among the others, so that the user sees it was paired.
        traits.push("generic.sensor@1");
        s.insert("code".into(), json!("unsupported"));
    }
    if traits.iter().any(|t| t.starts_with("sensor.") || t.starts_with("environment.") || t.starts_with("climate.") || t.starts_with("lock")) {
        // Half percents, on the endpoint or on the node.
        if let Some(v) = e.number(POWER_SOURCE, 12).or_else(|| Endpoint { node, id: 0 }.number(POWER_SOURCE, 12)) {
            s.insert("battery".into(), json!((v / 2.0).clamp(0.0, 100.0)));
        }
    }
    let has = |t: &str| traits.iter().any(|x| x.starts_with(t));
    let kind = if has("climate.") {
        "climate.zone"
    } else if has("fan") {
        "fan"
    } else if has("lock") {
        "lock"
    } else if has("light") {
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

/// The names of the modes a fan offers, from its `FanModeSequence` (and Smart when it has it).
fn fan_presets(e: &Endpoint) -> Vec<&'static str> {
    let Some(sequence) = e.number(FAN, FAN_SEQUENCE).and_then(|s| FAN_SEQUENCES.get(s as usize)) else { return vec![] };
    let mut modes: Vec<u64> = sequence.to_vec();
    // Bit 1 of the features: auto; the Smart mode comes with the sequences 2 and 3 in Matter 1.4.
    if e.number(FAN, 65532).is_some_and(|f| f as u64 & 2 == 0) {
        modes.retain(|m| *m != 5);
    }
    modes.iter().filter_map(|m| FAN_MODES.iter().find(|(v, _)| v == m).map(|(_, n)| *n)).collect()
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

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// A command of a cluster: cluster, name, payload.
    Invoke(u32, &'static str, Value),
    /// A value written to an attribute: cluster, attribute, value.
    Write(u32, u32, Value),
    /// A command that Matter wants timed (a door lock's): cluster, name, payload.
    Timed(u32, &'static str, Value),
}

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
    let switch = |on: bool| Command::Invoke(ON_OFF, if on { "on" } else { "off" }, json!({}));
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
                    commands.push(Command::Invoke(LEVEL, "moveToLevelWithOnOff", with_options(json!({"level": level, "transitionTime": time}))));
                }
                None if on == Some(true) => commands.push(switch(true)),
                None => {}
            }
            if let Some(k) = params.get("color_temp").and_then(Value::as_f64).filter(|k| *k > 0.0) {
                let mireds = (1_000_000.0 / k).round() as u64;
                commands.push(Command::Invoke(COLOR, "moveToColorTemperature", with_options(json!({"colorTemperatureMireds": mireds, "transitionTime": time}))));
            }
            if let Some(color) = params.get("color").and_then(Value::as_str) {
                let rgb = rgb(color)?;
                let capabilities = e.get(COLOR, 16394).and_then(Value::as_u64)?;
                if capabilities & HUE_SATURATION != 0 {
                    let (hue, saturation) = hue_saturation(rgb);
                    commands.push(Command::Invoke(COLOR, "moveToHueAndSaturation", with_options(json!({"hue": hue, "saturation": saturation, "transitionTime": time}))));
                } else if capabilities & XY != 0 {
                    let (x, y) = xy(rgb);
                    commands.push(Command::Invoke(COLOR, "moveToColor", with_options(json!({"colorX": x, "colorY": y, "transitionTime": time}))));
                } else {
                    return None;
                }
            }
            Some(commands)
        }
        ("cover.position", "set") => {
            let position = params.get("position").and_then(Value::as_f64)?.clamp(0.0, 100.0);
            Some(vec![Command::Invoke(COVER, "goToLiftPercentage", json!({"liftPercent100thsValue": ((100.0 - position) * 100.0).round() as u64}))])
        }
        ("cover.position", "stop") => Some(vec![Command::Invoke(COVER, "stopMotion", json!({}))]),
        ("climate.zone", "set") => thermostat(&e, params),
        ("fan", "set") => fan(&e, params),
        ("lock", "set") => {
            let locked = params.get("locked").and_then(Value::as_bool)?;
            Some(vec![Command::Timed(DOOR_LOCK, if locked { "lockDoor" } else { "unlockDoor" }, json!({}))])
        }
        ("lock", "open") if e.number(DOOR_LOCK, 65532).is_some_and(|f| f as u64 & UNBOLT != 0) => Some(vec![Command::Timed(DOOR_LOCK, "unboltDoor", json!({}))]),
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

/// The writes a setting of a thermostat makes: its mode first, then its setpoints, within its limits.
fn thermostat(e: &Endpoint, params: &State) -> Option<Vec<Command>> {
    let mut out = vec![];
    // Bits 0 and 1 of the features: it heats, it cools.
    let features = e.number(THERMOSTAT, 65532).map_or(1, |f| f as u64);
    let mode = match (params.get("mode").and_then(Value::as_str), params.get("on").and_then(Value::as_bool)) {
        (Some(m), _) => Some(MODES.iter().find(|(_, b)| *b == m)?.0),
        (None, Some(false)) => Some(0),
        // Switched on: as it was before, else to heat when it can.
        (None, Some(true)) if e.number(THERMOSTAT, SYSTEM_MODE) == Some(0.0) => Some(if features & 1 != 0 { 4 } else { 3 }),
        _ => None,
    };
    if let Some(m) = mode {
        let can = match m {
            3 | 6 => features & 2 != 0,
            4 | 5 => features & 1 != 0,
            1 => features & 32 != 0,
            _ => true,
        };
        if !can {
            return None;
        }
        out.push(Command::Write(THERMOSTAT, SYSTEM_MODE, json!(m)));
    }
    let limits = |attribute: u32, min: u32, max: u32| {
        e.get(THERMOSTAT, attribute).map(|_| (attribute, e.number(THERMOSTAT, min).unwrap_or(500.0), e.number(THERMOSTAT, max).unwrap_or(3500.0)))
    };
    let heat = limits(HEATING_SETPOINT, MIN_HEAT_SETPOINT, MAX_HEAT_SETPOINT);
    let cool = limits(COOLING_SETPOINT, MIN_COOL_SETPOINT, MAX_COOL_SETPOINT);
    let cooling = matches!(mode.or_else(|| e.number(THERMOSTAT, SYSTEM_MODE).map(|m| m as u64)), Some(3 | 6));
    let main = if cooling { cool.or(heat) } else { heat.or(cool) };
    for (param, target) in [("setpoint", main), ("heat_setpoint", heat), ("cool_setpoint", cool)] {
        if let Some(v) = params.get(param).and_then(Value::as_f64) {
            let (attribute, low, high) = target?;
            out.push(Command::Write(THERMOSTAT, attribute, json!((v * 100.0).round().clamp(low, high) as i64)));
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The writes a setting of a fan makes: its mode, or its speed, then its rocking and direction.
fn fan(e: &Endpoint, params: &State) -> Option<Vec<Command>> {
    let mut out = vec![];
    let on = params.get("on").and_then(Value::as_bool);
    let speed = params.get("speed").and_then(Value::as_f64);
    let preset = params.get("preset").and_then(Value::as_str);
    if on == Some(false) {
        return Some(vec![Command::Write(FAN, FAN_MODE, json!(0))]);
    }
    match (preset, speed) {
        (Some(name), _) => {
            if !fan_presets(e).contains(&name) {
                return None;
            }
            let mode = FAN_MODES.iter().find(|(_, n)| *n == name)?.0;
            out.push(Command::Write(FAN, FAN_MODE, json!(mode)));
        }
        (None, Some(v)) => out.push(Command::Write(FAN, FAN_PERCENT_SETTING, json!(v.round().clamp(1.0, 100.0) as u64))),
        // Switched on: Matter's « on » is the fan's own choice of speed.
        (None, None) if on == Some(true) => out.push(Command::Write(FAN, FAN_MODE, json!(4))),
        _ => {}
    }
    if let Some(rocking) = params.get("oscillating").and_then(Value::as_bool) {
        let support = e.number(FAN, FAN_ROCK_SUPPORT).map_or(0, |r| r as u64);
        if support == 0 {
            return None;
        }
        // The first way it can rock: left and right, up and down, round.
        let bit = [1u64, 2, 4].into_iter().find(|b| support & b != 0).unwrap_or(1);
        out.push(Command::Write(FAN, FAN_ROCK_SETTING, json!(if rocking { bit } else { 0 })));
    }
    if let Some(d) = params.get("direction").and_then(Value::as_str) {
        e.get(FAN, FAN_DIRECTION)?;
        out.push(Command::Write(FAN, FAN_DIRECTION, json!(if d == "reverse" { 1 } else { 0 })));
    }
    (!out.is_empty()).then_some(out)
}
