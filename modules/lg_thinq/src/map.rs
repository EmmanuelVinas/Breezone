//! What an LG appliance is in Breezone, from its type, its profile (what it reads and writes) and
//! its state (`{resource: {property: value}}`, or a list of them for an appliance in several units).

use breezone_module_sdk::{device, json, DeviceInfo, State, Value};

#[derive(Clone, Debug, PartialEq)]
pub enum Role {
    /// An air conditioner: `climate.zone`.
    Climate,
    /// A purifier, fan, dehumidifier, humidifier or ventilator: `fan`, its humidity aside.
    Fan,
    /// What an appliance with a cycle is doing (washer, dryer, dishwasher, oven, robot…), of a
    /// unit when it has several.
    Cycle(Option<String>),
    /// The minutes left of that cycle.
    Remaining(Option<String>),
    /// The temperature of a compartment of a refrigerator.
    Compartment(String),
    /// Whether a door of a refrigerator is open.
    Door(String),
    /// The air the appliance measures (temperature, humidity).
    Air,
}

#[derive(Clone, Debug)]
pub struct Part {
    pub reference: String,
    pub name: String,
    pub role: Role,
}

impl Part {
    pub fn info(&self) -> DeviceInfo {
        let (kind, traits): (&str, &[&str]) = match self.role {
            Role::Climate => ("climate.zone", &["climate.zone@1"]),
            Role::Fan => ("fan", &["fan@1"]),
            Role::Door(_) => ("door", &["sensor.contact@1"]),
            Role::Air => ("sensor", &["environment.sensor@1"]),
            Role::Cycle(_) | Role::Remaining(_) | Role::Compartment(_) => ("sensor", &["generic.sensor@1"]),
        };
        device(self.reference.clone(), kind, traits, self.name.clone())
    }
}

/// The appliances with a cycle, by their type.
const CYCLES: &[&str] = &[
    "DEVICE_WASHER",
    "DEVICE_DRYER",
    "DEVICE_WASHTOWER",
    "DEVICE_WASHTOWER_WASHER",
    "DEVICE_WASHTOWER_DRYER",
    "DEVICE_WASHCOMBO_MAIN",
    "DEVICE_WASHCOMBO_MINI",
    "DEVICE_DISH_WASHER",
    "DEVICE_STYLER",
    "DEVICE_SHOE_CARE",
    "DEVICE_OVEN",
    "DEVICE_COOKTOP",
    "DEVICE_MICROWAVE_OVEN",
    "DEVICE_ROBOT_CLEANER",
    "DEVICE_STICK_CLEANER",
];
const FANS: &[&str] = &["DEVICE_AIR_PURIFIER", "DEVICE_AIR_PURIFIER_FAN", "DEVICE_CEILING_FAN", "DEVICE_DEHUMIDIFIER", "DEVICE_HUMIDIFIER", "DEVICE_VENTILATOR"];
const FRIDGES: &[&str] = &["DEVICE_REFRIGERATOR", "DEVICE_KIMCHI_REFRIGERATOR", "DEVICE_WINE_CELLAR"];

/// LG's job modes of an air conditioner, and Breezone's.
const AIRCON_MODES: &[(&str, &str)] = &[("COOL", "cooling"), ("HEAT", "heating"), ("AIR_DRY", "dry"), ("FAN", "fan"), ("AUTO", "auto"), ("AIR_CLEAN", "fan")];

/// The properties of the profile (a list for an appliance in several units: the first).
fn properties(profile: &Value) -> &Value {
    match &profile["property"] {
        Value::Array(a) => a.first().unwrap_or(&Value::Null),
        p => p,
    }
}

/// The states of each unit: `(location, state)`, the location `None` for an appliance in one.
pub fn units(state: &Value) -> Vec<(Option<String>, &Value)> {
    match state {
        Value::Array(a) if a.len() > 1 => a.iter().map(|s| (s["location"]["locationName"].as_str().map(str::to_string), s)).collect(),
        Value::Array(a) => a.first().map(|s| vec![(None, s)]).unwrap_or_default(),
        s => vec![(None, s)],
    }
}

/// The values `property` of `resource` may be written with (an enum), in LG's order.
pub fn writable(profile: &Value, resource: &str, property: &str) -> Vec<String> {
    properties(profile)[resource][property]["value"]["w"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
}

fn can_write(profile: &Value, resource: &str, property: &str) -> bool {
    properties(profile)[resource][property]["mode"].as_array().is_some_and(|m| m.iter().any(|x| x == "w"))
}

/// The property of `operation` that switches the appliance on and off (`airConOperationMode`…).
pub fn power(profile: &Value) -> Option<String> {
    let operation = properties(profile)["operation"].as_object()?;
    operation.iter().find(|(_, p)| p["value"].to_string().contains("POWER_ON")).map(|(k, _)| k.clone())
}

/// The resource with the job mode (`airPurifierJobMode`…), when it can be chosen.
pub fn job_mode(profile: &Value) -> Option<String> {
    properties(profile).as_object()?.keys().find(|k| k.ends_with("JobMode") && !writable(profile, k, "currentJobMode").is_empty()).cloned()
}

/// The property of `airFlow` with the speed (`windStrength`, `windStrengthLevel`).
pub fn wind(profile: &Value) -> Option<String> {
    ["windStrength", "windStrengthLevel"].into_iter().find(|p| !writable(profile, "airFlow", p).is_empty()).map(str::to_string)
}

/// The speeds that may be chosen, slowest first (`AUTO` aside).
fn speeds(profile: &Value) -> Vec<String> {
    wind(profile).map(|w| writable(profile, "airFlow", &w).into_iter().filter(|s| s != "AUTO").collect()).unwrap_or_default()
}

/// The parts of an appliance (none for a type Breezone does not know yet).
pub fn parts(id: &str, name: &str, kind: &str, profile: &Value) -> Vec<Part> {
    let part = |suffix: &str, label: String, role: Role| Part { reference: if suffix.is_empty() { id.to_string() } else { format!("{id}/{suffix}") }, name: label, role };
    let props = properties(profile);
    let has = |resource: &str, property: &str| !props[resource][property].is_null();
    let mut out = vec![];
    if kind == "DEVICE_AIR_CONDITIONER" {
        out.push(part("", name.to_string(), Role::Climate));
    } else if FANS.contains(&kind) {
        out.push(part("", name.to_string(), Role::Fan));
        if has("humidity", "currentHumidity") || has("airQualitySensor", "humidity") || has("airQualitySensor", "temperature") {
            out.push(part("air", format!("{name} air"), Role::Air));
        }
    } else if CYCLES.contains(&kind) {
        let locations: Vec<Option<String>> = match &profile["property"] {
            Value::Array(a) if a.len() > 1 => a.iter().map(|p| p["location"]["locationName"].as_str().map(str::to_string)).collect(),
            _ => vec![None],
        };
        for loc in locations {
            let (suffix, label) = match &loc {
                Some(l) => (format!("{}/", l.to_lowercase()), format!("{name} {}", place(l)).trim().to_string()),
                None => (String::new(), name.to_string()),
            };
            out.push(part(&format!("{suffix}cycle"), label.clone(), Role::Cycle(loc.clone())));
            if kind != "DEVICE_ROBOT_CLEANER" && kind != "DEVICE_STICK_CLEANER" {
                out.push(part(&format!("{suffix}remaining"), format!("{label} fin"), Role::Remaining(loc)));
            }
        }
    } else if FRIDGES.contains(&kind) {
        for compartment in list_locations(&props["temperature"]) {
            out.push(part(&compartment.to_lowercase(), format!("{name} {}", place(&compartment)).trim().to_string(), Role::Compartment(compartment.clone())));
        }
        for door in list_locations(&props["doorStatus"]) {
            out.push(part(&format!("door/{}", door.to_lowercase()), format!("{name} porte {}", place(&door)).trim().to_string(), Role::Door(door.clone())));
        }
    }
    out
}

/// The `locationName` of a property given per location (a list), or `MAIN` alone.
fn list_locations(v: &Value) -> Vec<String> {
    match v {
        Value::Array(a) => a.iter().filter_map(|x| x["locationName"].as_str().map(str::to_string)).collect(),
        Value::Object(_) => vec!["MAIN".into()],
        _ => vec![],
    }
}

/// A location of LG, for a name.
fn place(location: &str) -> String {
    match location {
        "FRIDGE" => "réfrigérateur".into(),
        "FREEZER" => "congélateur".into(),
        "CONVERTIBLE" => "compartiment modulable".into(),
        "MAIN" => "".into(),
        "UPPER" | "TOP" => "haut".into(),
        "LOWER" | "BOTTOM" => "bas".into(),
        other => other.to_lowercase().replace('_', " "),
    }
    .trim()
    .to_string()
}

/// What a cycle is doing, in French as Breezone shows it.
pub fn cycle_text(state: &str) -> String {
    let fr = match state {
        "POWER_OFF" => "Éteint",
        "INITIAL" | "STANDBY" | "SLEEP" => "En attente",
        "RUNNING" | "WORKING" | "COOKING" | "CLEANING" => "En marche",
        "PAUSE" | "PAUSED" => "En pause",
        "END" | "COMPLETE" | "DONE" => "Terminé",
        "ERROR" => "En erreur",
        "RESERVED" => "Départ différé",
        "DETECTING" => "Détection du linge",
        "RINSING" => "Rinçage",
        "SPINNING" => "Essorage",
        "DRYING" => "Séchage",
        "COOLING" => "Refroidissement",
        "PREWASH" => "Prélavage",
        "SOAKING" => "Trempage",
        "STEAM_SOFTENING" | "REFRESHING" => "Vapeur",
        "PREHEATING" => "Préchauffage",
        "HOMING" | "CHARGING" => "En charge",
        "RETURNING" | "HOMING_RETURN" => "Retour à la base",
        _ => "",
    };
    if fr.is_empty() {
        let mut s = state.to_lowercase().replace('_', " ");
        if let Some(c) = s.get(..1) {
            s = c.to_uppercase() + &s[1..];
        }
        s
    } else {
        fr.to_string()
    }
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.parse().ok())
}

/// The temperature in °C of a resource given in both units (`temperatureInUnits`), or in its own.
fn celsius(state: &Value, field: &str) -> Option<f64> {
    if let Some(c) = state["temperatureInUnits"].as_array().and_then(|a| a.iter().find(|t| t["unit"] == "C")) {
        if let Some(v) = num(&c[field]) {
            return Some(v);
        }
    }
    let t = &state["temperature"];
    let v = num(&t[field])?;
    Some(if t["unit"] == "F" { ((v - 32.0) / 1.8 * 10.0).round() / 10.0 } else { v })
}

/// The state of a part, from the state of its appliance.
pub fn state(part: &Part, profile: &Value, state: &Value) -> State {
    let mut out = State::new();
    let one = units(state).first().map(|(_, s)| *s).unwrap_or(&Value::Null);
    let on = |s: &Value| power(profile).map(|p| s["operation"][&p] == "POWER_ON");
    match &part.role {
        Role::Climate => {
            let on = on(one).unwrap_or(false);
            out.insert("on".into(), json!(on));
            let room = celsius(one, "currentTemperature");
            let set = celsius(one, "targetTemperature").or_else(|| celsius(one, "coolTargetTemperature")).or_else(|| celsius(one, "heatTargetTemperature"));
            if let Some(t) = room {
                out.insert("room_temp".into(), json!(t));
            }
            if let Some(t) = set {
                out.insert("setpoint".into(), json!(t));
            }
            if let Some(h) = num(&one["airQualitySensor"]["humidity"]).or_else(|| num(&one["humidity"]["currentHumidity"])) {
                out.insert("humidity".into(), json!(h.round() as i64));
            }
            let lg = one["airConJobMode"]["currentJobMode"].as_str().unwrap_or("COOL");
            let mode = if on { AIRCON_MODES.iter().find(|(l, _)| *l == lg).map(|(_, b)| *b).unwrap_or("auto") } else { "stop" };
            out.insert("mode".into(), json!(mode));
            let demand = match (mode, room, set) {
                ("heating", Some(r), Some(sp)) => r < sp,
                ("cooling", Some(r), Some(sp)) => r > sp,
                ("dry" | "fan" | "auto", _, _) => true,
                _ => false,
            };
            out.insert("demand".into(), json!(demand));
            if let Some(level) = one["airQualitySensor"]["totalPollutionLevel"].as_str() {
                let q = match level {
                    "GOOD" => "good",
                    "NORMAL" => "regular",
                    _ => "bad",
                };
                out.insert("air_quality".into(), json!(q));
            }
        }
        Role::Fan => {
            out.insert("on".into(), json!(on(one).unwrap_or(false)));
            let speeds = speeds(profile);
            if let Some(w) = wind(profile) {
                if let Some(i) = one["airFlow"][&w].as_str().and_then(|s| speeds.iter().position(|x| x == s)) {
                    out.insert("speed".into(), json!(((i + 1) * 100 / speeds.len()) as i64));
                }
            }
            if let Some(job) = job_mode(profile) {
                let presets: Vec<String> = writable(profile, &job, "currentJobMode").iter().map(|m| m.to_lowercase()).collect();
                if let Some(m) = one[&job]["currentJobMode"].as_str() {
                    out.insert("preset".into(), json!(m.to_lowercase()));
                }
                out.insert("presets".into(), json!(presets));
            }
        }
        Role::Air => {
            if let Some(h) = num(&one["humidity"]["currentHumidity"]).or_else(|| num(&one["airQualitySensor"]["humidity"])) {
                out.insert("humidity".into(), json!(h));
            }
            if let Some(t) = num(&one["airQualitySensor"]["temperature"]) {
                out.insert("temperature".into(), json!(t));
            }
        }
        Role::Cycle(loc) | Role::Remaining(loc) => {
            let unit = units(state).into_iter().find(|(l, _)| l == loc).map(|(_, s)| s).unwrap_or(one);
            if let Role::Cycle(_) = part.role {
                let current = unit["runState"]["currentState"].as_str().unwrap_or("POWER_OFF");
                out.insert("text".into(), json!(cycle_text(current)));
                if let Some(b) = num(&unit["battery"]["percent"]) {
                    out.insert("value".into(), json!(b));
                    out.insert("unit".into(), json!("%"));
                }
            } else {
                let t = &unit["timer"];
                let left = num(&t["remainHour"]).unwrap_or(0.0) * 60.0 + num(&t["remainMinute"]).unwrap_or(0.0);
                let running = !matches!(unit["runState"]["currentState"].as_str(), Some("POWER_OFF" | "INITIAL" | "END" | "COMPLETE") | None);
                out.insert("value".into(), json!(if running { left } else { 0.0 }));
                out.insert("unit".into(), json!("min"));
            }
        }
        Role::Compartment(loc) => {
            let t = one["temperature"].as_array().and_then(|a| a.iter().find(|t| t["locationName"] == loc.as_str())).or(Some(&one["temperature"]).filter(|t| t.is_object()));
            if let Some(t) = t {
                if let Some(v) = num(&t["targetTemperature"]) {
                    let c = if t["unit"] == "F" { ((v - 32.0) / 1.8 * 10.0).round() / 10.0 } else { v };
                    out.insert("value".into(), json!(c));
                    out.insert("unit".into(), json!("°C"));
                }
            }
        }
        Role::Door(loc) => {
            let d = one["doorStatus"].as_array().and_then(|a| a.iter().find(|d| d["locationName"] == loc.as_str())).or(Some(&one["doorStatus"]).filter(|d| d.is_object()));
            if let Some(d) = d.and_then(|d| d["doorState"].as_str()) {
                out.insert("open".into(), json!(d == "OPEN"));
            }
        }
    }
    out
}

/// The orders for an action, each one `{resource: {property: value}}` sent on its own.
pub fn commands(part: &Part, profile: &Value, trait_name: &str, action: &str, params: &State) -> Option<Vec<Value>> {
    let mut out = vec![];
    let power_order = |on: bool| power(profile).map(|p| json!({"operation": {p: if on { "POWER_ON" } else { "POWER_OFF" }}}));
    match (&part.role, trait_name, action) {
        (Role::Climate, "climate.zone", "set") => {
            let mode = params.get("mode").and_then(Value::as_str);
            let on = match mode {
                Some("stop") => Some(false),
                Some(_) => Some(true),
                None => params.get("on").and_then(Value::as_bool),
            };
            if let Some(on) = on {
                out.push(power_order(on)?);
            }
            if let Some(m) = mode.filter(|m| *m != "stop") {
                let lg = AIRCON_MODES.iter().find(|(l, b)| *b == m && writable(profile, "airConJobMode", "currentJobMode").iter().any(|w| w == l)).map(|(l, _)| *l)?;
                out.push(json!({"airConJobMode": {"currentJobMode": lg}}));
            }
            let target = params.get("setpoint").or_else(|| params.get("cool_setpoint")).or_else(|| params.get("heat_setpoint")).and_then(Value::as_f64);
            if let Some(t) = target {
                let field = if can_write(profile, "temperature", "targetTemperature") {
                    "targetTemperature"
                } else if mode == Some("heating") || params.contains_key("heat_setpoint") {
                    "heatTargetTemperature"
                } else {
                    "coolTargetTemperature"
                };
                let value = if t.fract() == 0.0 { json!(t as i64) } else { json!(t) };
                out.push(json!({"temperature": {field: value, "unit": "C"}}));
            }
        }
        (Role::Fan, "fan", "set") => {
            if let Some(on) = params.get("on").and_then(Value::as_bool) {
                out.push(power_order(on)?);
            }
            if let Some(pct) = params.get("speed").and_then(Value::as_f64) {
                let speeds = speeds(profile);
                let w = wind(profile)?;
                let i = ((pct / 100.0 * speeds.len() as f64).ceil() as usize).clamp(1, speeds.len()) - 1;
                out.push(json!({"airFlow": {w: speeds.get(i)?}}));
            }
            if let Some(p) = params.get("preset").and_then(Value::as_str) {
                let job = job_mode(profile)?;
                let lg = writable(profile, &job, "currentJobMode").into_iter().find(|m| m.eq_ignore_ascii_case(p))?;
                out.push(json!({job: {"currentJobMode": lg}}));
            }
        }
        _ => return None,
    }
    (!out.is_empty()).then_some(out)
}
