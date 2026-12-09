//! What Breezone makes of the discovery messages (`<prefix>/<component>/[<node>/]<object>/config`
//! and `<prefix>/device/<object>/config`), in the format Home Assistant defined and most firmwares
//! publish: entities grouped by the device they belong to, each turned into traits.

use breezone_module_sdk::{device, json, serde_json, DeviceInfo, Map, State, Value};
use std::collections::{BTreeMap, HashMap};

/// The short keys of the format and what they stand for.
const ABBREVIATIONS: &[(&str, &str)] = &[
    ("act_t", "action_topic"),
    ("act_tpl", "action_template"),
    ("atype", "automation_type"),
    ("avty", "availability"),
    ("avty_mode", "availability_mode"),
    ("avty_t", "availability_topic"),
    ("avty_tpl", "availability_template"),
    ("bri_cmd_t", "brightness_command_topic"),
    ("bri_cmd_tpl", "brightness_command_template"),
    ("bri_scl", "brightness_scale"),
    ("bri_stat_t", "brightness_state_topic"),
    ("bri_tpl", "brightness_value_template"),
    ("clr_temp_cmd_t", "color_temp_command_topic"),
    ("clr_temp_cmd_tpl", "color_temp_command_template"),
    ("clr_temp_k", "color_temp_kelvin"),
    ("clr_temp_stat_t", "color_temp_state_topic"),
    ("clr_temp_tpl", "color_temp_value_template"),
    ("cmd_t", "command_topic"),
    ("cmd_tpl", "command_template"),
    ("curr_hum_t", "current_humidity_topic"),
    ("curr_hum_tpl", "current_humidity_template"),
    ("curr_temp_t", "current_temperature_topic"),
    ("curr_temp_tpl", "current_temperature_template"),
    ("dev", "device"),
    ("dir_cmd_t", "direction_command_topic"),
    ("dir_cmd_tpl", "direction_command_template"),
    ("dir_stat_t", "direction_state_topic"),
    ("dir_val_tpl", "direction_value_template"),
    ("dev_cla", "device_class"),
    ("ent_cat", "entity_category"),
    ("evt_typ", "event_types"),
    ("json_attr_t", "json_attributes_topic"),
    ("json_attr_tpl", "json_attributes_template"),
    ("max_mirs", "max_mireds"),
    ("min_mirs", "min_mireds"),
    ("max_klv", "max_kelvin"),
    ("min_klv", "min_kelvin"),
    ("mode_cmd_t", "mode_command_topic"),
    ("mode_cmd_tpl", "mode_command_template"),
    ("mode_stat_t", "mode_state_topic"),
    ("mode_stat_tpl", "mode_state_template"),
    ("o", "origin"),
    ("obj_id", "object_id"),
    ("on_cmd_type", "on_command_type"),
    ("ops", "options"),
    ("osc_cmd_t", "oscillation_command_topic"),
    ("osc_cmd_tpl", "oscillation_command_template"),
    ("osc_stat_t", "oscillation_state_topic"),
    ("osc_val_tpl", "oscillation_value_template"),
    ("opt", "optimistic"),
    ("p", "platform"),
    ("pl", "payload"),
    ("pl_avail", "payload_available"),
    ("pct_cmd_t", "percentage_command_topic"),
    ("pct_cmd_tpl", "percentage_command_template"),
    ("pct_stat_t", "percentage_state_topic"),
    ("pct_val_tpl", "percentage_value_template"),
    ("pl_cls", "payload_close"),
    ("pl_lock", "payload_lock"),
    ("pl_not_avail", "payload_not_available"),
    ("pl_off", "payload_off"),
    ("pl_on", "payload_on"),
    ("pl_open", "payload_open"),
    ("pl_osc_off", "payload_oscillation_off"),
    ("pl_osc_on", "payload_oscillation_on"),
    ("pl_prs", "payload_press"),
    ("pl_stop", "payload_stop"),
    ("pl_unlk", "payload_unlock"),
    ("pos_clsd", "position_closed"),
    ("pos_open", "position_open"),
    ("pos_t", "position_topic"),
    ("pr_mode_cmd_t", "preset_mode_command_topic"),
    ("pr_mode_cmd_tpl", "preset_mode_command_template"),
    ("pr_mode_stat_t", "preset_mode_state_topic"),
    ("pr_mode_val_tpl", "preset_mode_value_template"),
    ("pr_modes", "preset_modes"),
    ("pos_tpl", "position_template"),
    ("ret", "retain"),
    ("rgb_cmd_t", "rgb_command_topic"),
    ("rgb_stat_t", "rgb_state_topic"),
    ("rgb_val_tpl", "rgb_value_template"),
    ("set_pos_t", "set_position_topic"),
    ("set_pos_tpl", "set_position_template"),
    ("spd_rng_max", "speed_range_max"),
    ("spd_rng_min", "speed_range_min"),
    ("stat_cla", "state_class"),
    ("stat_closing", "state_closing"),
    ("stat_clsd", "state_closed"),
    ("stat_jammed", "state_jammed"),
    ("stat_locked", "state_locked"),
    ("stat_locking", "state_locking"),
    ("stat_off", "state_off"),
    ("stat_on", "state_on"),
    ("stat_open", "state_open"),
    ("stat_opening", "state_opening"),
    ("stat_stopped", "state_stopped"),
    ("stat_t", "state_topic"),
    ("stat_unlocked", "state_unlocked"),
    ("stat_unlocking", "state_unlocking"),
    ("stat_tpl", "state_value_template"),
    ("stype", "subtype"),
    ("sup_clrm", "supported_color_modes"),
    ("t", "topic"),
    ("temp_cmd_t", "temperature_command_topic"),
    ("temp_cmd_tpl", "temperature_command_template"),
    ("temp_hi_cmd_t", "temperature_high_command_topic"),
    ("temp_hi_stat_t", "temperature_high_state_topic"),
    ("temp_hi_stat_tpl", "temperature_high_state_template"),
    ("temp_lo_cmd_t", "temperature_low_command_topic"),
    ("temp_lo_stat_t", "temperature_low_state_topic"),
    ("temp_lo_stat_tpl", "temperature_low_state_template"),
    ("temp_stat_t", "temperature_state_topic"),
    ("temp_stat_tpl", "temperature_state_template"),
    ("temp_unit", "temperature_unit"),
    ("uniq_id", "unique_id"),
    ("unit_of_meas", "unit_of_measurement"),
    ("val_tpl", "value_template"),
];

/// The short keys of `device` and `origin`.
const DEVICE_ABBREVIATIONS: &[(&str, &str)] = &[
    ("cns", "connections"),
    ("cu", "configuration_url"),
    ("hw", "hw_version"),
    ("ids", "identifiers"),
    ("mdl", "model"),
    ("mdl_id", "model_id"),
    ("mf", "manufacturer"),
    ("sa", "suggested_area"),
    ("sn", "serial_number"),
    ("sw", "sw_version"),
    ("url", "support_url"),
];

/// The components Breezone does not drive yet: told in the diagnostic.
pub const IGNORED: &[&str] = &[
    "alarm_control_panel",
    "camera",
    "device_tracker",
    "humidifier",
    "image",
    "lawn_mower",
    "notify",
    "scene",
    "siren",
    "tag",
    "text",
    "update",
    "vacuum",
    "valve",
    "water_heater",
];

fn expand(map: &Map<String, Value>, table: &[(&str, &str)]) -> Map<String, Value> {
    map.iter().map(|(k, v)| (table.iter().find(|(short, _)| short == k).map(|(_, long)| long.to_string()).unwrap_or_else(|| k.clone()), v.clone())).collect()
}

/// A configuration with its keys spelled out and `~` replaced by its base topic.
fn expanded(raw: &Map<String, Value>) -> Map<String, Value> {
    let mut c = expand(raw, ABBREVIATIONS);
    for key in ["device", "origin"] {
        if let Some(Value::Object(d)) = c.get(key) {
            let d = expand(d, DEVICE_ABBREVIATIONS);
            c.insert(key.into(), Value::Object(d));
        }
    }
    if let Some(Value::Array(list)) = c.get("availability") {
        let list: Vec<Value> = list.iter().map(|a| a.as_object().map(|a| Value::Object(expand(a, ABBREVIATIONS))).unwrap_or_else(|| a.clone())).collect();
        c.insert("availability".into(), Value::Array(list));
    }
    if let Some(base) = c.get("~").and_then(Value::as_str).map(str::to_string) {
        let tilde = |v: &mut Value| {
            if let Some(t) = v.as_str() {
                if let Some(rest) = t.strip_prefix('~') {
                    *v = json!(format!("{base}{rest}"));
                } else if let Some(head) = t.strip_suffix('~') {
                    *v = json!(format!("{head}{base}"));
                }
            }
        };
        for (k, v) in c.iter_mut() {
            if k.ends_with("_topic") || k == "topic" {
                tilde(v);
            }
        }
        if let Some(Value::Array(list)) = c.get_mut("availability") {
            for a in list.iter_mut() {
                if let Some(t) = a.get_mut("topic") {
                    tilde(t);
                }
            }
        }
    }
    c
}

/// One entity of the discovery.
#[derive(Debug, Clone, PartialEq)]
pub struct Entity {
    pub component: String,
    /// The last part of its discovery topic, or its key in `cmps`.
    pub object: String,
    pub config: Map<String, Value>,
}

impl Entity {
    fn text(&self, key: &str) -> Option<&str> {
        self.config.get(key).and_then(Value::as_str)
    }

    /// A payload of its configuration as the text it is published as (`true` and `ON` alike).
    fn payload(&self, key: &str, default: &str) -> String {
        match self.config.get(key) {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Null) | None => default.to_string(),
            Some(v) => v.to_string(),
        }
    }

    fn number(&self, key: &str, default: f64) -> f64 {
        self.config.get(key).and_then(Value::as_f64).unwrap_or(default)
    }

    /// What tells its device apart: the first of its identifiers or connections; itself without.
    fn device_key(&self) -> String {
        let d = &self.config.get("device").cloned().unwrap_or_default();
        let id = match &d["identifiers"] {
            Value::Array(list) => list.first().and_then(Value::as_str).map(str::to_string),
            Value::String(s) => Some(s.clone()),
            _ => None,
        };
        id.or_else(|| d["connections"].as_array()?.first()?.as_array()?.get(1)?.as_str().map(str::to_string))
            .or_else(|| self.text("unique_id").map(str::to_string))
            .unwrap_or_else(|| format!("{}_{}", self.component, self.object))
    }

    fn device_name(&self) -> Option<String> {
        self.config.get("device")?.get("name")?.as_str().map(str::to_string)
    }

    /// Its own name: none when it is its device's main feature (`name: null`).
    fn name(&self) -> Option<String> {
        self.text("name").filter(|n| !n.is_empty()).map(str::to_string)
    }

    /// Published by a firmware Breezone has a module of its own for.
    pub fn by_known_firmware(&self) -> bool {
        let d = self.config.get("device").cloned().unwrap_or_default();
        let origin = self.config.get("origin").and_then(|o| o["name"].as_str()).unwrap_or_default().to_lowercase();
        let software = d["sw_version"].as_str().unwrap_or_default().to_lowercase();
        let via = d["via_device"].as_str().unwrap_or_default().to_lowercase();
        ["zigbee2mqtt", "esphome", "tasmota", "shelly"].iter().any(|k| origin.contains(k) || software.starts_with(k))
            || via.starts_with("zigbee2mqtt")
            || self.device_key().starts_with("zigbee2mqtt_")
    }

    /// The topics it reads.
    pub fn topics(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .config
            .iter()
            .filter(|(k, _)| (k.ends_with("_topic") && !k.contains("command")) || k.as_str() == "topic")
            .filter(|(k, _)| k.as_str() != "json_attributes_topic")
            .filter_map(|(_, v)| v.as_str().map(str::to_string))
            .collect();
        if let Some(list) = self.config.get("availability").and_then(Value::as_array) {
            out.extend(list.iter().filter_map(|a| a["topic"].as_str().map(str::to_string)));
        }
        out
    }

    fn role(&self) -> Role {
        let class = self.text("device_class").unwrap_or_default();
        match self.component.as_str() {
            "switch" => Role::Switch,
            "light" if self.text("schema").is_none_or(|s| s == "default" || s == "basic" || s == "json") => Role::Light,
            "cover" => Role::Cover,
            "climate" => Role::Climate,
            "fan" => Role::Fan,
            "lock" => Role::Lock,
            "sensor" => {
                let unit = self.text("unit_of_measurement").unwrap_or_default();
                match class {
                    "temperature" => Role::Measure("temperature", temperature_factor(unit)),
                    "humidity" if unit == "%" || unit.is_empty() => Role::Measure("humidity", Scale::Same),
                    "pressure" | "atmospheric_pressure" if unit == "hPa" || unit == "mbar" => Role::Measure("pressure", Scale::Same),
                    "pressure" | "atmospheric_pressure" if unit == "kPa" => Role::Measure("pressure", Scale::Times(10.0)),
                    "carbon_dioxide" => Role::Measure("co2", Scale::Same),
                    "illuminance" => Role::Measure("illuminance", Scale::Same),
                    "power" if unit == "W" || unit.is_empty() => Role::Measure("power", Scale::Same),
                    "power" if unit == "kW" => Role::Measure("power", Scale::Times(1000.0)),
                    "energy" if unit == "kWh" || unit.is_empty() => Role::Measure("energy_in", Scale::Same),
                    "energy" if unit == "Wh" => Role::Measure("energy_in", Scale::Times(0.001)),
                    "energy" if unit == "MWh" => Role::Measure("energy_in", Scale::Times(1000.0)),
                    "battery" if unit == "%" || unit.is_empty() => Role::Battery,
                    _ => Role::GenericSensor,
                }
            }
            "binary_sensor" => match class {
                "motion" | "moving" => Role::Detector("motion"),
                "occupancy" | "presence" => Role::Detector("presence"),
                "door" | "window" | "opening" | "garage_door" => Role::Detector("open"),
                "moisture" => Role::Detector("leak"),
                "smoke" => Role::Detector("smoke"),
                "vibration" => Role::Detector("vibration"),
                _ => Role::GenericSensor,
            },
            "device_automation" | "event" => Role::Trigger,
            "button" => Role::GenericButton,
            "number" => Role::GenericNumber,
            "select" => Role::GenericSelect,
            _ => Role::Ignored,
        }
    }
}

fn temperature_factor(unit: &str) -> Scale {
    if unit.contains('F') {
        Scale::Fahrenheit
    } else {
        Scale::Same
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Scale {
    Same,
    Times(f64),
    Fahrenheit,
}

impl Scale {
    fn apply(self, v: f64) -> f64 {
        match self {
            Scale::Same => v,
            Scale::Times(f) => v * f,
            Scale::Fahrenheit => ((v - 32.0) / 1.8 * 10.0).round() / 10.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Role {
    Switch,
    Light,
    Cover,
    Climate,
    Fan,
    Lock,
    /// A number of `environment.sensor`, `energy.power` or `energy.meter`: its field.
    Measure(&'static str, Scale),
    /// A yes or no of a `sensor.*` trait: its field.
    Detector(&'static str),
    Battery,
    /// A press of a remote (`device_automation`, `event`).
    Trigger,
    GenericButton,
    GenericNumber,
    GenericSelect,
    GenericSensor,
    Ignored,
}

/// The entities the broker announced, by their discovery topic.
#[derive(Default)]
pub struct Discovery {
    pub entities: BTreeMap<String, Entity>,
}

impl Discovery {
    /// Takes in a message of the discovery prefix; true when the entities changed.
    pub fn take(&mut self, prefix: &str, topic: &str, payload: &[u8]) -> bool {
        let Some(rest) = topic.strip_prefix(prefix).and_then(|r| r.strip_prefix('/')).and_then(|r| r.strip_suffix("/config")) else { return false };
        let parts: Vec<&str> = rest.split('/').collect();
        let raw: Option<Map<String, Value>> = if payload.is_empty() { None } else { serde_json::from_slice::<Value>(payload).ok().and_then(|v| v.as_object().cloned()) };
        if !payload.is_empty() && raw.is_none() {
            return false;
        }
        match parts[..] {
            ["device", object] => {
                let before = self.entities.len();
                let key = format!("device/{object}/");
                self.entities.retain(|k, _| !k.starts_with(&key));
                let Some(raw) = raw else { return self.entities.len() != before };
                let shared = expanded(&raw);
                let Some(components) = raw.get("cmps").or_else(|| raw.get("components")).and_then(Value::as_object) else { return true };
                for (id, c) in components {
                    let Some(c) = c.as_object() else { continue };
                    let mut config: Map<String, Value> = shared.iter().filter(|(k, _)| *k != "cmps" && *k != "components").map(|(k, v)| (k.clone(), v.clone())).collect();
                    config.extend(expanded(c));
                    let Some(component) = config.get("platform").and_then(Value::as_str).map(str::to_string) else { continue };
                    self.entities.insert(format!("{key}{id}"), Entity { component, object: id.clone(), config });
                }
                true
            }
            [component, .., object] if parts.len() <= 3 => match raw {
                Some(raw) => {
                    let entity = Entity { component: component.to_string(), object: object.to_string(), config: expanded(&raw) };
                    self.entities.insert(rest.to_string(), entity.clone()) != Some(entity)
                }
                None => self.entities.remove(rest).is_some(),
            },
            _ => false,
        }
    }

    /// The topics all its entities read.
    pub fn topics(&self) -> Vec<String> {
        let mut out: Vec<String> = self.entities.values().flat_map(Entity::topics).collect();
        out.sort();
        out.dedup();
        out
    }

    /// The Breezone devices of the entities, `known` included or not.
    pub fn devices(&self, known: bool) -> Vec<Device> {
        let mut groups: BTreeMap<String, Vec<&Entity>> = BTreeMap::new();
        for e in self.entities.values().filter(|e| known || !e.by_known_firmware()) {
            groups.entry(e.device_key()).or_default().push(e);
        }
        groups.into_iter().flat_map(|(key, entities)| devices_of(&key, &entities)).collect()
    }
}

/// A Breezone device: some entities of one device, each filling a trait.
#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub reference: String,
    pub name: String,
    parts: Vec<(Role, Entity)>,
}

fn safe(text: &str) -> String {
    text.chars().map(|c| if c.is_ascii_alphanumeric() || "_.:-".contains(c) { c } else { '_' }).collect()
}

fn devices_of(key: &str, entities: &[&Entity]) -> Vec<Device> {
    let key = safe(key);
    let device_name = entities.iter().find_map(|e| e.device_name()).unwrap_or_else(|| entities[0].name().unwrap_or_else(|| entities[0].object.clone()));
    let name_of = |e: &Entity| match e.name() {
        Some(n) if n != device_name => format!("{device_name} {n}"),
        _ => device_name.clone(),
    };
    let single = entities.len() == 1;
    let own =
        |e: &Entity, role: Role| Device { reference: if single { key.clone() } else { format!("{key}/{}", safe(&e.object)) }, name: name_of(e), parts: vec![(role, e.clone())] };
    let roles: Vec<(Role, &Entity)> = entities.iter().map(|e| (e.role(), *e)).filter(|(r, _)| *r != Role::Ignored).collect();
    let actuator = |r: &Role| matches!(r, Role::Switch | Role::Light | Role::Cover | Role::Climate | Role::Fan | Role::Lock);
    let meter = |r: &Role| matches!(r, Role::Measure("power" | "energy_in", _));

    let mut out = vec![];
    let actuators: Vec<&(Role, &Entity)> = roles.iter().filter(|(r, _)| actuator(r)).collect();
    let mut meters_taken = false;
    if let [(role, e)] = actuators[..] {
        let mut parts = vec![(*role, (*e).clone())];
        let mut fields = vec![];
        for (r, m) in roles.iter().filter(|(r, _)| meter(r)) {
            if let Role::Measure(f, _) = r {
                if !fields.contains(f) {
                    fields.push(*f);
                    parts.push((*r, (*m).clone()));
                }
            }
        }
        meters_taken = true;
        out.push(Device { reference: key.clone(), name: device_name.clone(), parts });
    } else {
        out.extend(actuators.iter().map(|(r, e)| own(e, *r)));
    }

    // The measures and detectors of the device together, as long as no field is told twice.
    let mut sensors: Vec<(Role, Entity)> = vec![];
    let mut fields: Vec<&str> = vec![];
    let mut alone: Vec<Device> = vec![];
    for (r, e) in &roles {
        let field = match r {
            Role::Measure(f, _) if meter(r) && meters_taken => {
                // Already with its actuator, unless a second one of the same field.
                if out[0].parts.iter().any(|(_, x)| x == *e) {
                    continue;
                }
                *f
            }
            Role::Measure(f, _) | Role::Detector(f) => *f,
            _ => continue,
        };
        if fields.contains(&field) {
            alone.push(own(e, *r));
        } else {
            fields.push(field);
            sensors.push((*r, (*e).clone()));
        }
    }
    let batteries: Vec<&Entity> = roles.iter().filter(|(r, _)| *r == Role::Battery).map(|(_, e)| *e).collect();
    let sensor_like = sensors.iter().any(|(r, _)| matches!(r, Role::Detector(_) | Role::Measure("temperature" | "humidity" | "pressure" | "co2" | "illuminance", _)));
    match batteries.first() {
        Some(b) if sensor_like => sensors.push((Role::Battery, (*b).clone())),
        _ => alone.extend(batteries.iter().map(|b| own(b, Role::GenericSensor))),
    }
    if !sensors.is_empty() {
        let reference = if out.iter().any(|d| d.reference == key) { format!("{key}/sensors") } else { key.clone() };
        out.push(Device { reference, name: device_name.clone(), parts: sensors });
    }
    out.extend(alone);

    let triggers: Vec<(Role, Entity)> = roles.iter().filter(|(r, _)| *r == Role::Trigger).map(|(r, e)| (*r, (*e).clone())).collect();
    if !triggers.is_empty() {
        let reference = if out.iter().any(|d| d.reference == key) { format!("{key}/remote") } else { key.clone() };
        out.push(Device { reference, name: device_name.clone(), parts: triggers });
    }
    for (r, e) in &roles {
        if matches!(r, Role::GenericButton | Role::GenericNumber | Role::GenericSelect | Role::GenericSensor) {
            out.push(own(e, *r));
        }
    }
    out
}

/// What a template of the configuration gives from a payload: `{{ value }}`, `{{ value_json.a.b }}`,
/// `{{ value_json['a'] }}`, a literal, a list (`[value_json.v, 99]`), `x if condition else y`
/// with a comparison to a literal, followed by simple filters. Anything else is not evaluated
/// (`None`).
pub fn render(template: Option<&str>, payload: &[u8]) -> Option<Value> {
    let text = String::from_utf8_lossy(payload).trim().to_string();
    let Some(template) = template.map(str::trim).filter(|t| !t.is_empty()) else { return Some(Value::String(text)) };
    let inner = template.strip_prefix("{{")?.strip_suffix("}}")?.trim();
    let json = std::cell::OnceCell::new();
    let ctx = Context { text: &text, json: &json };
    if let Some((then, rest)) = split_outside(inner, " if ") {
        let (condition, otherwise) = split_outside(rest, " else ")?;
        return if ctx.truth(condition)? { ctx.expression(then) } else { ctx.expression(otherwise) };
    }
    ctx.expression(inner)
}

struct Context<'a> {
    text: &'a str,
    json: &'a std::cell::OnceCell<Option<Value>>,
}

impl Context<'_> {
    /// A term followed by its filters.
    fn expression(&self, expression: &str) -> Option<Value> {
        let mut pieces = split_all(expression, '|').into_iter().map(str::trim);
        let mut value = self.term(pieces.next()?)?;
        for filter in pieces {
            value = apply(filter, value)?;
        }
        Some(value)
    }

    fn term(&self, term: &str) -> Option<Value> {
        let term = term.trim();
        if let Some(list) = term.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
            return split_all(list, ',').into_iter().map(|t| self.term(t)).collect::<Option<Vec<_>>>().map(Value::Array);
        }
        if let Some(q) = ['\'', '"'].into_iter().find(|q| term.len() >= 2 && term.starts_with(*q) && term.ends_with(*q)) {
            return Some(json!(term.trim_matches(q)));
        }
        match term {
            "value" => return Some(Value::String(self.text.to_string())),
            "true" | "True" => return Some(json!(true)),
            "false" | "False" => return Some(json!(false)),
            "none" | "None" => return Some(Value::Null),
            _ => {}
        }
        if let Ok(n) = term.parse::<f64>() {
            return Some(json!(n));
        }
        let path = term.strip_prefix("value_json")?;
        let mut v: Value = self.json.get_or_init(|| serde_json::from_str(self.text).ok()).clone()?;
        let mut rest = path;
        while !rest.is_empty() {
            if let Some(r) = rest.strip_prefix('.') {
                let end = r.find(['.', '[']).unwrap_or(r.len());
                v = v.get(&r[..end])?.clone();
                rest = &r[end..];
            } else {
                let r = rest.strip_prefix('[')?;
                let end = r.find(']')?;
                let key = r[..end].trim();
                v = match key.trim_matches(['\'', '"']) {
                    k if k.len() != key.len() => v.get(k)?.clone(),
                    k => v.get(k.parse::<usize>().ok()?)?.clone(),
                };
                rest = &r[end + 1..];
            }
        }
        Some(v)
    }

    /// A condition: an expression, or two compared.
    fn truth(&self, condition: &str) -> Option<bool> {
        for op in ["==", "!=", ">=", "<=", ">", "<"] {
            if let Some((a, b)) = split_outside(condition, op) {
                let (a, b) = (self.expression(a)?, self.expression(b)?);
                return Some(match (number(&a), number(&b), op) {
                    (Some(x), Some(y), _) => match op {
                        "==" => x == y,
                        "!=" => x != y,
                        ">=" => x >= y,
                        "<=" => x <= y,
                        ">" => x > y,
                        _ => x < y,
                    },
                    (_, _, "==") => as_text(&a) == as_text(&b),
                    (_, _, "!=") => as_text(&a) != as_text(&b),
                    _ => return None,
                });
            }
        }
        Some(match self.expression(condition)? {
            Value::Bool(b) => b,
            Value::Number(n) => n.as_f64() != Some(0.0),
            Value::String(s) => !s.is_empty(),
            Value::Null => false,
            Value::Array(a) => !a.is_empty(),
            Value::Object(o) => !o.is_empty(),
        })
    }
}

fn apply(filter: &str, value: Value) -> Option<Value> {
    let name = filter.split('(').next().unwrap_or_default().trim();
    Some(match name {
        "float" | "int" | "round" => {
            let n = number(&value)?;
            match name {
                "int" => json!(n.trunc() as i64),
                "round" => {
                    let digits: i32 = filter.split_once('(').and_then(|(_, a)| a.trim_end_matches(')').trim().parse().ok()).unwrap_or(0);
                    let f = 10f64.powi(digits);
                    json!((n * f).round() / f)
                }
                _ => json!(n),
            }
        }
        "min" | "max" => {
            let numbers = value.as_array()?.iter().map(number).collect::<Option<Vec<f64>>>()?;
            let pick = if name == "min" { numbers.into_iter().reduce(f64::min) } else { numbers.into_iter().reduce(f64::max) };
            json!(pick?)
        }
        "lower" => json!(as_text(&value).to_lowercase()),
        "upper" => json!(as_text(&value).to_uppercase()),
        "string" | "trim" => json!(as_text(&value).trim()),
        "default" => value,
        _ => return None,
    })
}

/// Splits at the first `separator` outside quotes and brackets.
fn split_outside<'a>(text: &'a str, separator: &str) -> Option<(&'a str, &'a str)> {
    let (mut quote, mut depth) = (None, 0i32);
    for (i, c) in text.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(c),
            (None, '[' | '(') => depth += 1,
            (None, ']' | ')') => depth -= 1,
            (None, _) if depth == 0 && text[i..].starts_with(separator) => return Some((text[..i].trim(), text[i + separator.len()..].trim())),
            _ => {}
        }
    }
    None
}

fn split_all(text: &str, separator: char) -> Vec<&str> {
    let mut out = vec![];
    let mut rest = text;
    while let Some((head, tail)) = split_outside(rest, &separator.to_string()) {
        out.push(head);
        rest = tail;
    }
    out.push(rest.trim());
    out
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.trim().parse().ok())
}

pub fn as_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}

/// `{{ value }}` of a command template, replaced.
fn fill(template: Option<&str>, value: &str) -> Option<String> {
    let Some(t) = template else { return Some(value.to_string()) };
    let mut out = t.to_string();
    for spelling in ["{{ value }}", "{{value}}"] {
        out = out.replace(spelling, value);
    }
    (!out.contains("{{") && !out.contains("{%")).then_some(out)
}

/// What the device last published, by topic.
pub type Published = HashMap<String, Vec<u8>>;

/// A publication to make for an action: topic, payload, retained.
pub type Command = (String, String, bool);

/// Breezone's modes and those of the format.
const MODES: [(&str, &str); 7] = [("stop", "off"), ("heating", "heat"), ("cooling", "cool"), ("auto", "auto"), ("auto", "heat_cool"), ("fan", "fan_only"), ("dry", "dry")];

impl Device {
    pub fn info(&self) -> DeviceInfo {
        let mut traits: Vec<&str> = vec![];
        for (role, _) in &self.parts {
            let t = match role {
                Role::Switch => "switch.relay@1",
                Role::Light => "light@1",
                Role::Cover => "cover.position@1",
                Role::Climate => "climate.zone@1",
                Role::Fan => "fan@1",
                Role::Lock => "lock@1",
                Role::Measure("power", _) => "energy.power@1",
                Role::Measure("energy_in", _) => "energy.meter@1",
                Role::Measure(..) | Role::Battery => "environment.sensor@1",
                Role::Detector("motion") => "sensor.motion@1",
                Role::Detector("presence") => "sensor.presence@1",
                Role::Detector("open") => "sensor.contact@1",
                Role::Detector("smoke") => "sensor.smoke@1",
                Role::Detector("vibration") => "sensor.vibration@1",
                Role::Detector(_) => "sensor.leak@1",
                Role::Trigger => "button@1",
                Role::GenericButton => "generic.button@1",
                Role::GenericNumber => "generic.number@1",
                Role::GenericSelect => "generic.select@1",
                Role::GenericSensor | Role::Ignored => "generic.sensor@1",
            };
            if !traits.contains(&t) {
                traits.push(t);
            }
        }
        // The battery of a detector alone belongs to its trait, not to a measure.
        if self.parts.iter().all(|(r, _)| matches!(r, Role::Detector(_) | Role::Battery)) {
            traits.retain(|t| *t != "environment.sensor@1");
        }
        let has = |t: &str| traits.iter().any(|x| x.starts_with(t));
        let kind = if has("climate.") {
            "climate.zone"
        } else if has("light") {
            "light"
        } else if has("cover.") {
            "shutter"
        } else if has("switch.") {
            "switch.relay"
        } else if has("fan@") {
            "fan"
        } else if has("lock@") {
            "lock"
        } else if has("sensor.") || has("environment.") || has("energy.") {
            "sensor"
        } else if has("button@") {
            "remote"
        } else {
            "other"
        };
        device(self.reference.clone(), kind, &traits, self.name.clone())
    }

    /// Whether the device says it is online; true until it says otherwise.
    fn available(&self, published: &Published) -> bool {
        let Some((_, e)) = self.parts.first() else { return true };
        let mut said = vec![];
        let mut check = |topic: Option<&str>, template: Option<&str>, on: String, off: String| {
            let Some(payload) = topic.and_then(|t| published.get(t)) else { return };
            let Some(v) = render(template, payload).map(|v| as_text(&v)) else { return };
            if v == on {
                said.push(true);
            } else if v == off {
                said.push(false);
            }
        };
        if let Some(list) = e.config.get("availability").and_then(Value::as_array) {
            for a in list {
                let text = |k: &str, d: &str| a.get(k).map(as_text).unwrap_or_else(|| d.to_string());
                check(a["topic"].as_str(), a["value_template"].as_str(), text("payload_available", "online"), text("payload_not_available", "offline"));
            }
        }
        check(e.text("availability_topic"), e.text("availability_template"), e.payload("payload_available", "online"), e.payload("payload_not_available", "offline"));
        match e.text("availability_mode") {
            Some("any") => said.is_empty() || said.contains(&true),
            _ => !said.contains(&false),
        }
    }

    /// Its state from what was published; `None` until every value its traits require is known.
    pub fn state(&self, published: &Published) -> Option<State> {
        if !self.available(published) {
            return None;
        }
        let mut s = State::new();
        let read = |e: &Entity, topic: &str, template: &str| -> Option<Value> { render(e.text(template), published.get(e.text(topic)?)?) };
        for (role, e) in &self.parts {
            match role {
                Role::Switch => {
                    let v = as_text(&read(e, "state_topic", "value_template")?);
                    let on = e.payload("state_on", &e.payload("payload_on", "ON"));
                    s.insert("on".into(), json!(v == on));
                }
                Role::Light => light_state(e, published, &mut s)?,
                Role::Cover => {
                    let open = e.number("position_open", 100.0);
                    let closed = e.number("position_closed", 0.0);
                    let state = read(e, "state_topic", "value_template").map(|v| as_text(&v));
                    let position = read(e, "position_topic", "position_template").and_then(|v| number(&v)).map(|p| (p - closed) / (open - closed) * 100.0).or_else(|| {
                        let state = state.as_deref()?;
                        if state == e.payload("state_open", "open") {
                            Some(100.0)
                        } else if state == e.payload("state_closed", "closed") {
                            Some(0.0)
                        } else {
                            None
                        }
                    })?;
                    s.insert("position".into(), json!(position.round().clamp(0.0, 100.0) as i64));
                    let moving = match state.as_deref() {
                        Some(x) if x == e.payload("state_opening", "opening") => "opening",
                        Some(x) if x == e.payload("state_closing", "closing") => "closing",
                        _ => "stopped",
                    };
                    s.insert("moving".into(), json!(moving));
                    s.insert("stoppable".into(), json!(!matches!(e.config.get("payload_stop"), Some(Value::Null))));
                }
                Role::Climate => climate_state(e, published, &mut s)?,
                Role::Fan => fan_state(e, published, &mut s)?,
                Role::Lock => {
                    let v = as_text(&read(e, "state_topic", "value_template")?);
                    let status = [
                        ("locked", "state_locked", "LOCKED"),
                        ("unlocked", "state_unlocked", "UNLOCKED"),
                        ("locking", "state_locking", "LOCKING"),
                        ("unlocking", "state_unlocking", "UNLOCKING"),
                        ("open", "state_open", "OPEN"),
                        ("opening", "state_opening", "OPENING"),
                        ("jammed", "state_jammed", "JAMMED"),
                    ]
                    .into_iter()
                    .find(|(_, key, default)| v == e.payload(key, default))
                    .map(|(ours, ..)| ours)?;
                    s.insert("locked".into(), json!(matches!(status, "locked" | "locking")));
                    s.insert("status".into(), json!(status));
                    s.insert("openable".into(), json!(e.config.get("payload_open").is_some_and(|p| !p.is_null())));
                }
                Role::Measure(field, scale) => match read(e, "state_topic", "value_template").and_then(|v| number(&v)) {
                    Some(v) => {
                        s.insert((*field).into(), json!(scale.apply(v)));
                    }
                    None if matches!(*field, "power" | "energy_in") => return None,
                    None => {}
                },
                Role::Battery => {
                    if let Some(v) = read(e, "state_topic", "value_template").and_then(|v| number(&v)) {
                        s.insert("battery".into(), json!(v.clamp(0.0, 100.0)));
                    }
                }
                Role::Detector(field) => {
                    let v = as_text(&read(e, "state_topic", "value_template")?);
                    s.insert((*field).into(), json!(v == e.payload("payload_on", "ON")));
                }
                Role::Trigger => {
                    s.insert("buttons".into(), json!(self.buttons().iter().map(|(_, b, _)| *b).max().unwrap_or(1)));
                }
                Role::GenericButton => {}
                Role::GenericNumber => {
                    let v = number(&read(e, "state_topic", "value_template")?)?;
                    s.insert("value".into(), json!(v));
                    s.insert("min".into(), json!(e.number("min", 1.0)));
                    s.insert("max".into(), json!(e.number("max", 100.0)));
                    s.insert("step".into(), json!(e.number("step", 1.0)));
                    if let Some(unit) = e.text("unit_of_measurement") {
                        s.insert("unit".into(), json!(unit));
                    }
                }
                Role::GenericSelect => {
                    s.insert("value".into(), json!(as_text(&read(e, "state_topic", "value_template")?)));
                    s.insert("options".into(), e.config.get("options").cloned().unwrap_or_else(|| json!([])));
                }
                Role::GenericSensor | Role::Ignored => {
                    let v = read(e, "state_topic", "value_template")?;
                    if e.component == "binary_sensor" {
                        s.insert("code".into(), json!(if as_text(&v) == e.payload("payload_on", "ON") { "yes" } else { "no" }));
                    } else if let Some(n) = number(&v).filter(|_| e.text("unit_of_measurement").is_some() || v.is_number()) {
                        s.insert("value".into(), json!(n));
                        if let Some(unit) = e.text("unit_of_measurement") {
                            s.insert("unit".into(), json!(unit));
                        }
                    } else {
                        s.insert("text".into(), json!(as_text(&v)));
                    }
                }
            }
        }
        (!s.is_empty() || self.parts.iter().any(|(r, _)| *r == Role::GenericButton)).then_some(s)
    }

    /// The presses of its triggers: (topic, payload or event type, button, press).
    pub fn buttons(&self) -> Vec<(String, u32, &'static str)> {
        let mut values = vec![];
        for (role, e) in &self.parts {
            if *role != Role::Trigger {
                continue;
            }
            if e.component == "event" {
                values.extend(e.config.get("event_types").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string));
            } else {
                let kind = e.text("type").unwrap_or_default();
                let subtype = e.text("subtype").unwrap_or_default();
                values.push(format!("{subtype}_{kind}"));
            }
        }
        presses(&values)
    }

    /// A press this message makes, if any: (button, press).
    pub fn pressed(&self, topic: &str, payload: &[u8]) -> Option<(u32, &'static str)> {
        let buttons = self.buttons();
        for (role, e) in &self.parts {
            if *role != Role::Trigger {
                continue;
            }
            let value = if e.component == "event" {
                if e.text("state_topic") != Some(topic) {
                    continue;
                }
                let v = render(e.text("value_template"), payload)?;
                let v: Value = if v.is_string() { serde_json::from_str(v.as_str()?).unwrap_or(v) } else { v };
                v.get("event_type").map(as_text)?
            } else {
                if e.text("topic") != Some(topic) {
                    continue;
                }
                let got = render(e.text("value_template"), payload).map(|v| as_text(&v))?;
                if e.config.get("payload").is_some_and(|p| as_text(p) != got) {
                    continue;
                }
                format!("{}_{}", e.text("subtype").unwrap_or_default(), e.text("type").unwrap_or_default())
            };
            if let Some((_, b, p)) = buttons.iter().find(|(v, ..)| *v == value) {
                return Some((*b, p));
            }
        }
        None
    }

    /// What to publish for an action.
    pub fn command(&self, trait_name: &str, action: &str, params: &State) -> Option<Vec<Command>> {
        let on = params.get("on").and_then(Value::as_bool);
        for (role, e) in &self.parts {
            let retain = e.config.get("retain").and_then(Value::as_bool).unwrap_or(false);
            let to = |topic: &str, payload: String| (topic.to_string(), payload, retain);
            let command = || e.text("command_topic");
            let out = match (role, trait_name, action) {
                (Role::Switch, "switch.relay", "set") => vec![to(command()?, if on? { e.payload("payload_on", "ON") } else { e.payload("payload_off", "OFF") })],
                (Role::Light, "light", "set") => light_command(e, params, retain)?,
                (Role::Cover, "cover.position", "set") => {
                    let p = params.get("position")?.as_f64()?;
                    match e.text("set_position_topic") {
                        Some(t) => {
                            let (open, closed) = (e.number("position_open", 100.0), e.number("position_closed", 0.0));
                            let v = (closed + p / 100.0 * (open - closed)).round().to_string();
                            let payload = e.text("set_position_template").map(|tpl| tpl.replace("{{ position }}", &v).replace("{{position}}", &v)).unwrap_or(v);
                            vec![to(t, payload)]
                        }
                        None if p >= 100.0 => vec![to(command()?, e.payload("payload_open", "OPEN"))],
                        None if p <= 0.0 => vec![to(command()?, e.payload("payload_close", "CLOSE"))],
                        None => return None,
                    }
                }
                (Role::Cover, "cover.position", "stop") => match e.config.get("payload_stop") {
                    Some(Value::Null) => return None,
                    _ => vec![to(command()?, e.payload("payload_stop", "STOP"))],
                },
                (Role::Climate, "climate.zone", "set") => climate_command(e, params, retain)?,
                (Role::Fan, "fan", "set") => fan_command(e, params, retain)?,
                (Role::Lock, "lock", "set") => {
                    let locked = params.get("locked")?.as_bool()?;
                    vec![to(command()?, if locked { e.payload("payload_lock", "LOCK") } else { e.payload("payload_unlock", "UNLOCK") })]
                }
                (Role::Lock, "lock", "open") => match e.config.get("payload_open") {
                    Some(p) if !p.is_null() => vec![to(command()?, as_text(p))],
                    _ => return None,
                },
                (Role::GenericButton, "generic.button", "press") => vec![to(command()?, fill(e.text("command_template"), &e.payload("payload_press", "PRESS"))?)],
                (Role::GenericNumber, "generic.number", "set") => {
                    let v = params.get("value")?.as_f64()?.clamp(e.number("min", 1.0), e.number("max", 100.0));
                    let text = if v.fract() == 0.0 { format!("{}", v as i64) } else { v.to_string() };
                    vec![to(command()?, fill(e.text("command_template"), &text)?)]
                }
                (Role::GenericSelect, "generic.select", "set") => {
                    let v = params.get("value")?.as_str()?;
                    let options = e.config.get("options").and_then(Value::as_array)?;
                    if !options.iter().any(|o| o == v) {
                        return None;
                    }
                    vec![to(command()?, fill(e.text("command_template"), v)?)]
                }
                _ => continue,
            };
            return Some(out);
        }
        None
    }
}

/// `button_1_short_press`, `double`, `turn_on_button_short_press` are a press of a button; any
/// other value is a button of its own.
fn presses(values: &[String]) -> Vec<(String, u32, &'static str)> {
    let mut out: Vec<(String, u32, &'static str)> = vec![];
    let mut others = vec![];
    for value in values {
        let lower = value.to_lowercase();
        let press = if lower.contains("double") {
            Some("double")
        } else if lower.contains("long") || lower.contains("hold") {
            Some("long")
        } else if lower.contains("short") || lower.contains("single") || lower.ends_with("press") {
            Some("single")
        } else {
            None
        };
        match press {
            Some(press) => {
                let number = lower.split(|c: char| !c.is_ascii_digit()).find_map(|w| w.parse().ok()).unwrap_or(1);
                out.push((value.clone(), number, press));
            }
            None => others.push(value.clone()),
        }
    }
    let first = out.iter().map(|(_, n, _)| *n).max().unwrap_or(0) + 1;
    out.extend(others.into_iter().zip(first..).map(|(value, n)| (value, n, "single")));
    out
}

fn kelvin(mireds: f64) -> i64 {
    ((1_000_000.0 / mireds / 10.0).round() * 10.0) as i64
}

fn light_state(e: &Entity, published: &Published, s: &mut State) -> Option<()> {
    let scale = e.number("brightness_scale", 255.0);
    let kelvins = e.config.get("color_temp_kelvin").and_then(Value::as_bool).unwrap_or(false);
    let (min_m, max_m) = (e.number("min_mireds", 153.0), e.number("max_mireds", 500.0));
    let mut color = None;
    let (brightness, temp) = if e.text("schema") == Some("json") {
        let v: Value = serde_json::from_slice(published.get(e.text("state_topic")?)?).ok()?;
        s.insert("on".into(), json!(as_text(&v["state"]) == "ON"));
        if let (Some(r), Some(g), Some(b)) = (v["color"]["r"].as_u64(), v["color"]["g"].as_u64(), v["color"]["b"].as_u64()) {
            color = Some(format!("#{r:02x}{g:02x}{b:02x}"));
        }
        (v["brightness"].as_f64(), v["color_temp"].as_f64())
    } else {
        let read = |topic: &str, template: &str| render(e.text(template), published.get(e.text(topic)?)?);
        let state = as_text(&read("state_topic", "state_value_template")?);
        s.insert("on".into(), json!(state == e.payload("payload_on", "ON")));
        if let Some(rgb) = read("rgb_state_topic", "rgb_value_template") {
            let parts: Vec<u8> = as_text(&rgb).split(',').filter_map(|p| p.trim().parse().ok()).collect();
            if let [r, g, b] = parts[..] {
                color = Some(format!("#{r:02x}{g:02x}{b:02x}"));
            }
        }
        (read("brightness_state_topic", "brightness_value_template").and_then(|v| number(&v)), read("color_temp_state_topic", "color_temp_value_template").and_then(|v| number(&v)))
    };
    if let Some(b) = brightness {
        s.insert("brightness".into(), json!((b / scale * 100.0).round().clamp(0.0, 100.0) as i64));
    }
    if let Some(t) = temp.filter(|t| *t > 0.0) {
        let k = if kelvins { ((t / 10.0).round() * 10.0) as i64 } else { kelvin(t) };
        s.insert("color_temp".into(), json!(k));
        s.insert("color_temp_min".into(), json!(e.config.get("min_kelvin").and_then(Value::as_i64).unwrap_or_else(|| kelvin(max_m))));
        s.insert("color_temp_max".into(), json!(e.config.get("max_kelvin").and_then(Value::as_i64).unwrap_or_else(|| kelvin(min_m))));
    }
    if let Some(c) = color {
        s.insert("color".into(), json!(c));
    }
    Some(())
}

fn hex(color: &str) -> Option<(u8, u8, u8)> {
    let c = color.strip_prefix('#')?;
    if c.len() != 6 {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&c[i..i + 2], 16).ok();
    Some((byte(0)?, byte(2)?, byte(4)?))
}

fn light_command(e: &Entity, params: &State, retain: bool) -> Option<Vec<Command>> {
    let on = params.get("on").and_then(Value::as_bool);
    let scale = e.number("brightness_scale", 255.0);
    let kelvins = e.config.get("color_temp_kelvin").and_then(Value::as_bool).unwrap_or(false);
    let (min_m, max_m) = (e.number("min_mireds", 153.0), e.number("max_mireds", 500.0));
    let brightness = params.get("brightness").and_then(Value::as_f64).map(|b| (b / 100.0 * scale).round() as i64);
    let temp = params.get("color_temp").and_then(Value::as_f64).map(|k| if kelvins { k.round() as i64 } else { (1_000_000.0 / k).clamp(min_m, max_m).round() as i64 });
    let color = params.get("color").and_then(Value::as_str).and_then(hex);
    let command = e.text("command_topic")?;
    if e.text("schema") == Some("json") {
        let mut out = Map::new();
        if let Some(on) = on {
            out.insert("state".into(), json!(if on { "ON" } else { "OFF" }));
        }
        if let Some(b) = brightness {
            out.insert("brightness".into(), json!(b));
        }
        if let Some(t) = temp {
            out.insert("color_temp".into(), json!(t));
        }
        if let Some((r, g, b)) = color {
            out.insert("color".into(), json!({"r": r, "g": g, "b": b}));
        }
        if let Some(ms) = params.get("transition_ms").and_then(Value::as_f64) {
            out.insert("transition".into(), json!(ms / 1000.0));
        }
        return (!out.is_empty()).then(|| vec![(command.to_string(), Value::Object(out).to_string(), retain)]);
    }
    let mut out = vec![];
    let mut add = |topic: Option<&str>, payload: String| -> Option<()> {
        out.push((topic?.to_string(), payload, retain));
        Some(())
    };
    let skip_on = brightness.is_some() && e.text("on_command_type") == Some("brightness");
    match on {
        Some(true) if !skip_on => add(Some(command), e.payload("payload_on", "ON"))?,
        Some(false) => add(Some(command), e.payload("payload_off", "OFF"))?,
        _ => {}
    }
    if on != Some(false) {
        if let Some(b) = brightness {
            add(e.text("brightness_command_topic"), fill(e.text("brightness_command_template"), &b.to_string())?)?;
        }
        if let Some(t) = temp {
            add(e.text("color_temp_command_topic"), fill(e.text("color_temp_command_template"), &t.to_string())?)?;
        }
        if let Some((r, g, b)) = color {
            add(e.text("rgb_command_topic"), format!("{r},{g},{b}"))?;
        }
    }
    (!out.is_empty()).then_some(out)
}

fn climate_modes(e: &Entity) -> Vec<String> {
    e.config
        .get("modes")
        .and_then(Value::as_array)
        .map(|m| m.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_else(|| ["auto", "off", "cool", "heat", "dry", "fan_only"].map(str::to_string).to_vec())
}

fn climate_state(e: &Entity, published: &Published, s: &mut State) -> Option<()> {
    let read = |topic: &str, template: &str| render(e.text(template), published.get(e.text(topic)?)?);
    let fahrenheit = e.text("temperature_unit") == Some("F");
    let temp = |topic: &str, template: &str| {
        let v = number(&read(topic, template)?)?;
        Some(if fahrenheit { Scale::Fahrenheit.apply(v) } else { v })
    };
    let mode = read("mode_state_topic", "mode_state_template").map(|v| as_text(&v));
    let room = temp("current_temperature_topic", "current_temperature_template");
    let target = temp("temperature_state_topic", "temperature_state_template");
    let heat = temp("temperature_low_state_topic", "temperature_low_state_template");
    let cool = temp("temperature_high_state_topic", "temperature_high_state_template");
    let setpoint = match mode.as_deref() {
        Some("cool") => target.or(cool),
        _ => target.or(heat).or(cool),
    };
    if room.is_none() && setpoint.is_none() && mode.is_none() {
        return None;
    }
    let on = mode.as_deref().is_none_or(|m| m != "off");
    s.insert("on".into(), json!(on));
    for (field, v) in [("room_temp", room), ("setpoint", setpoint), ("heat_setpoint", heat), ("cool_setpoint", cool)] {
        if let Some(v) = v {
            s.insert(field.into(), json!(v));
        }
    }
    if let Some(h) = read("current_humidity_topic", "current_humidity_template").and_then(|v| number(&v)) {
        s.insert("humidity".into(), json!(h.round().clamp(0.0, 100.0) as i64));
    }
    if let Some(m) = mode.as_deref().and_then(|m| MODES.iter().find(|(_, x)| *x == m)) {
        s.insert("mode".into(), json!(m.0));
    }
    let action = read("action_topic", "action_template").map(|v| as_text(&v));
    let demand = match action.as_deref() {
        Some(a) => matches!(a, "heating" | "cooling" | "drying" | "preheating" | "defrosting"),
        None => on && matches!((room, setpoint), (Some(r), Some(sp)) if r < sp),
    };
    s.insert("demand".into(), json!(demand));
    Some(())
}

fn climate_command(e: &Entity, params: &State, retain: bool) -> Option<Vec<Command>> {
    let on = params.get("on").and_then(Value::as_bool);
    let modes = climate_modes(e);
    let has = |m: &str| modes.iter().any(|x| x == m);
    let mut out = vec![];
    let wanted = match (params.get("mode").and_then(Value::as_str), on) {
        (Some(m), _) => {
            let theirs = MODES.iter().filter(|(b, _)| *b == m).map(|(_, x)| *x).find(|x| has(x))?;
            Some(theirs.to_string())
        }
        (None, Some(false)) => Some("off".to_string()),
        (None, Some(true)) => {
            ["heat", "auto", "heat_cool", "cool"].into_iter().find(|m| has(m)).or_else(|| modes.iter().map(String::as_str).find(|m| *m != "off")).map(str::to_string)
        }
        _ => None,
    };
    if let Some(m) = wanted {
        if !has(&m) {
            return None;
        }
        out.push((e.text("mode_command_topic")?.to_string(), fill(e.text("mode_command_template"), &m)?, retain));
    }
    let fahrenheit = e.text("temperature_unit") == Some("F");
    let step = e.config.get("temp_step").or_else(|| e.config.get("precision")).and_then(Value::as_f64).unwrap_or(if fahrenheit { 1.0 } else { 0.5 });
    let (low, high) = (e.number("min_temp", if fahrenheit { 45.0 } else { 7.0 }), e.number("max_temp", if fahrenheit { 95.0 } else { 35.0 }));
    for (param, topic, template) in [
        ("setpoint", "temperature_command_topic", "temperature_command_template"),
        ("heat_setpoint", "temperature_low_command_topic", ""),
        ("cool_setpoint", "temperature_high_command_topic", ""),
    ] {
        let Some(mut v) = params.get(param).and_then(Value::as_f64) else { continue };
        if fahrenheit {
            v = v * 1.8 + 32.0;
        }
        let v = ((v / step).round() * step).clamp(low, high);
        let topic = e.text(topic).or_else(|| (param == "heat_setpoint").then(|| e.text("temperature_command_topic")).flatten())?;
        let text = if v.fract() == 0.0 { format!("{}", v as i64) } else { format!("{v}") };
        out.push((topic.to_string(), fill(e.text(template), &text)?, retain));
    }
    (!out.is_empty()).then_some(out)
}

fn fan_state(e: &Entity, published: &Published, s: &mut State) -> Option<()> {
    let read = |topic: &str, template: &str| render(e.text(template), published.get(e.text(topic)?)?);
    let on = as_text(&read("state_topic", "state_value_template")?) == e.payload("payload_on", "ON");
    s.insert("on".into(), json!(on));
    let (low, high) = (e.number("speed_range_min", 1.0), e.number("speed_range_max", 100.0));
    if let Some(v) = read("percentage_state_topic", "percentage_value_template").and_then(|v| number(&v)) {
        let pct = if v <= 0.0 { 0.0 } else { (v - low + 1.0) / (high - low + 1.0) * 100.0 };
        s.insert("speed".into(), json!(pct.round().clamp(0.0, 100.0) as i64));
    }
    if let Some(v) = read("preset_mode_state_topic", "preset_mode_value_template") {
        s.insert("preset".into(), json!(as_text(&v)));
    }
    if let Some(list) = e.config.get("preset_modes").and_then(Value::as_array) {
        s.insert("presets".into(), json!(list.iter().filter_map(Value::as_str).collect::<Vec<_>>()));
    }
    if let Some(v) = read("oscillation_state_topic", "oscillation_value_template") {
        s.insert("oscillating".into(), json!(as_text(&v) == e.payload("payload_oscillation_on", "oscillate_on")));
    }
    if let Some(v) = read("direction_state_topic", "direction_value_template").map(|v| as_text(&v)).filter(|v| v == "forward" || v == "reverse") {
        s.insert("direction".into(), json!(v));
    }
    Some(())
}

fn fan_command(e: &Entity, params: &State, retain: bool) -> Option<Vec<Command>> {
    let mut out = vec![];
    let mut add = |topic: &str, template: &str, value: String| -> Option<()> {
        out.push((e.text(topic)?.to_string(), fill(e.text(template), &value)?, retain));
        Some(())
    };
    let speed = params.get("speed").and_then(Value::as_f64);
    match params.get("on").and_then(Value::as_bool) {
        // A speed given switches it on by itself.
        Some(true) if speed.is_none() || e.text("percentage_command_topic").is_none() => add("command_topic", "command_template", e.payload("payload_on", "ON"))?,
        Some(false) => add("command_topic", "command_template", e.payload("payload_off", "OFF"))?,
        _ => {}
    }
    if let Some(pct) = speed {
        let (low, high) = (e.number("speed_range_min", 1.0), e.number("speed_range_max", 100.0));
        let v = (low - 1.0 + pct / 100.0 * (high - low + 1.0)).ceil().clamp(low, high);
        add("percentage_command_topic", "percentage_command_template", format!("{}", v as i64))?;
    }
    if let Some(p) = params.get("preset").and_then(Value::as_str) {
        if !e.config.get("preset_modes").and_then(Value::as_array).is_some_and(|l| l.iter().any(|x| x == p)) {
            return None;
        }
        add("preset_mode_command_topic", "preset_mode_command_template", p.to_string())?;
    }
    if let Some(o) = params.get("oscillating").and_then(Value::as_bool) {
        let payload = if o { e.payload("payload_oscillation_on", "oscillate_on") } else { e.payload("payload_oscillation_off", "oscillate_off") };
        add("oscillation_command_topic", "oscillation_command_template", payload)?;
    }
    if let Some(d) = params.get("direction").and_then(Value::as_str) {
        add("direction_command_topic", "direction_command_template", d.to_string())?;
    }
    (!out.is_empty()).then_some(out)
}
