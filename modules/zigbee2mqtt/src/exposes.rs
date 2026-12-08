//! What Breezone makes of a device, from the `exposes` Zigbee2MQTT describes it with.

use breezone_module_sdk::{json, DeviceInfo, State, Value};

/// `access` of a feature: it can be set.
const SET: u64 = 2;

#[derive(Debug, Clone, PartialEq)]
pub struct Light {
    pub state: Value,
    pub brightness: Option<(String, f64)>,
    /// Property, lowest and highest mireds.
    pub color_temp: Option<(String, f64, f64)>,
}

/// One value a device publishes, and what it fills.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Switch(Value),
    Light(Light),
    Cover(String),
    /// A number of `environment.sensor`, `energy.power` or `energy.meter`: field, property.
    Number(&'static str, String),
    /// A yes or no: field, property, whether the device says the opposite (a contact says closed).
    Detector(&'static str, String, bool),
    /// The actions of a remote, in the order of its buttons: (value, button, press).
    Buttons(Vec<(String, u32, &'static str)>),
    /// What no other trait describes.
    GenericSensor(Value),
    GenericSwitch(Value),
    GenericSelect(Value),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub reference: String,
    /// The name Zigbee2MQTT publishes it under.
    pub topic: String,
    pub name: String,
    pub parts: Vec<Part>,
}

impl Device {
    pub fn info(&self) -> DeviceInfo {
        let mut traits: Vec<&str> = vec![];
        for part in &self.parts {
            let t = match part {
                Part::Switch(_) => "switch.relay@1",
                Part::Light(_) => "light@1",
                Part::Cover(_) => "cover.position@1",
                Part::Number("power", _) => "energy.power@1",
                Part::Number("energy_in", _) => "energy.meter@1",
                Part::Number(..) => "environment.sensor@1",
                Part::Detector("presence", ..) => "sensor.presence@1",
                Part::Detector("motion", ..) => "sensor.motion@1",
                Part::Detector("open", ..) => "sensor.contact@1",
                Part::Detector(..) => "sensor.leak@1",
                Part::Buttons(_) => "button@1",
                Part::GenericSensor(_) => "generic.sensor@1",
                Part::GenericSwitch(_) => "generic.switch@1",
                Part::GenericSelect(_) => "generic.select@1",
            };
            if !traits.contains(&t) {
                traits.push(t);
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
        breezone_module_sdk::device(self.reference.clone(), kind, &traits, self.name.clone())
    }

    /// Its state from what it last published; `None` until every required value is known.
    pub fn state(&self, published: &State) -> Option<State> {
        let mut s = State::new();
        let number = |p: &str| published.get(p).and_then(Value::as_f64);
        let on = |f: &Value| {
            let v = published.get(f["property"].as_str()?)?;
            Some(*v == f["value_on"] || v.as_bool() == Some(true))
        };
        for part in &self.parts {
            match part {
                Part::Switch(f) | Part::GenericSwitch(f) => {
                    s.insert("on".into(), json!(on(f)?));
                }
                Part::Light(l) => {
                    s.insert("on".into(), json!(on(&l.state)?));
                    if let Some((p, max)) = &l.brightness {
                        if let Some(v) = number(p) {
                            s.insert("brightness".into(), json!((v / max * 100.0).round().clamp(0.0, 100.0) as i64));
                        }
                    }
                    if let Some((p, low, high)) = &l.color_temp {
                        if let Some(mireds) = number(p).filter(|m| *m > 0.0) {
                            s.insert("color_temp".into(), json!(kelvin(mireds)));
                            s.insert("color_temp_min".into(), json!(kelvin(*high)));
                            s.insert("color_temp_max".into(), json!(kelvin(*low)));
                        }
                    }
                }
                Part::Cover(p) => {
                    s.insert("position".into(), json!(number(p)?.round().clamp(0.0, 100.0) as i64));
                    s.insert("stoppable".into(), json!(true));
                }
                Part::Number(field, p) => match number(p) {
                    Some(v) => {
                        s.insert((*field).into(), json!(v));
                    }
                    None if matches!(*field, "power" | "energy_in") => return None,
                    None => {}
                },
                Part::Detector(field, p, inverted) => {
                    s.insert((*field).into(), json!(published.get(p)?.as_bool()? != *inverted));
                }
                Part::Buttons(actions) => {
                    s.insert("buttons".into(), json!(actions.iter().map(|(_, b, _)| *b).max().unwrap_or(1)));
                }
                Part::GenericSensor(f) => match published.get(f["property"].as_str()?)? {
                    v if v.is_number() => {
                        s.insert("value".into(), v.clone());
                        if let Some(unit) = f["unit"].as_str() {
                            s.insert("unit".into(), json!(unit));
                        }
                    }
                    v => {
                        s.insert("text".into(), json!(v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())));
                    }
                },
                Part::GenericSelect(f) => {
                    s.insert("value".into(), json!(published.get(f["property"].as_str()?)?.as_str()?));
                    s.insert("options".into(), f["values"].clone());
                }
            }
        }
        // The battery belongs to the sensors: no other trait has a field for it.
        if self.parts.iter().any(|p| matches!(p, Part::Detector(..) | Part::Number("temperature" | "humidity" | "pressure" | "co2" | "illuminance", _))) {
            if let Some(b) = number("battery") {
                s.insert("battery".into(), json!(b.clamp(0.0, 100.0)));
            }
        }
        (!s.is_empty()).then_some(s)
    }

    /// What to publish on its `set` topic for an action.
    pub fn command(&self, trait_name: &str, action: &str, params: &State) -> Option<Value> {
        let mut out = State::new();
        let switch = |f: &Value, on: bool, out: &mut State| {
            let value = if on { f["value_on"].clone() } else { f["value_off"].clone() };
            out.insert(f["property"].as_str().unwrap_or("state").to_string(), value);
        };
        let on = params.get("on").and_then(Value::as_bool);
        for part in &self.parts {
            match (part, trait_name, action) {
                (Part::Switch(f), "switch.relay", "set") | (Part::GenericSwitch(f), "generic.switch", "set") => switch(f, on?, &mut out),
                (Part::Light(l), "light", "set") => {
                    if let Some(on) = on {
                        switch(&l.state, on, &mut out);
                    }
                    if let (Some((p, max)), Some(v)) = (&l.brightness, params.get("brightness").and_then(Value::as_f64)) {
                        out.insert(p.clone(), json!((v / 100.0 * max).round() as i64));
                    }
                    if let (Some((p, low, high)), Some(k)) = (&l.color_temp, params.get("color_temp").and_then(Value::as_f64)) {
                        out.insert(p.clone(), json!((1_000_000.0 / k).clamp(*low, *high).round() as i64));
                    }
                    if let Some(hex) = params.get("color").and_then(Value::as_str) {
                        out.insert("color".into(), json!({ "hex": hex }));
                    }
                    if let Some(ms) = params.get("transition_ms").and_then(Value::as_f64) {
                        out.insert("transition".into(), json!(ms / 1000.0));
                    }
                }
                (Part::Cover(p), "cover.position", "set") => {
                    out.insert(p.clone(), params.get("position")?.clone());
                }
                (Part::Cover(p), "cover.position", "stop") => {
                    // `position_left` goes with `state_left`.
                    out.insert(p.replacen("position", "state", 1), json!("STOP"));
                }
                (Part::GenericSelect(f), "generic.select", "set") => {
                    out.insert(f["property"].as_str()?.to_string(), params.get("value")?.clone());
                }
                _ => {}
            }
        }
        (!out.is_empty()).then_some(Value::Object(out))
    }
}

fn kelvin(mireds: f64) -> i64 {
    ((1_000_000.0 / mireds / 10.0).round() * 10.0) as i64
}

fn features(expose: &Value) -> impl Iterator<Item = &Value> {
    expose["features"].as_array().into_iter().flatten()
}

fn feature<'a>(expose: &'a Value, name: &str) -> Option<&'a Value> {
    features(expose).find(|f| f["name"] == name)
}

fn property(expose: &Value) -> Option<String> {
    expose["property"].as_str().map(str::to_string)
}

/// `single`, `1_double`, `button_2_hold` are a press of a button; any other value is a button of
/// its own.
fn buttons(values: &[Value]) -> Vec<(String, u32, &'static str)> {
    let mut others = vec![];
    let mut out = vec![];
    for value in values.iter().filter_map(Value::as_str) {
        let press = [("single", "single"), ("double", "double"), ("hold", "long"), ("long", "long")].iter().find_map(|(suffix, press)| Some((value.strip_suffix(suffix)?, *press)));
        match press {
            Some((head, press)) if head.is_empty() || head.ends_with('_') => {
                let number = head.split('_').find_map(|w| w.parse().ok()).unwrap_or(1);
                out.push((value.to_string(), number, press));
            }
            _ => others.push(value.to_string()),
        }
    }
    let first = out.iter().map(|(_, n, _)| *n).max().unwrap_or(0) + 1;
    out.extend(others.into_iter().zip(first..).map(|(value, n)| (value, n, "single")));
    out
}

/// The Breezone devices of one device of `bridge/devices`.
pub fn devices_of(device: &Value) -> Vec<Device> {
    let (Some(address), Some(topic)) = (device["ieee_address"].as_str(), device["friendly_name"].as_str()) else { return vec![] };
    if device["type"] == "Coordinator" || device["disabled"] == true {
        return vec![];
    }
    let exposes: Vec<&Value> = device["definition"]["exposes"].as_array().into_iter().flatten().collect();
    let mut actuators: Vec<(Option<String>, Part)> = vec![];
    let mut shared: Vec<Part> = vec![];
    let mut alarms: Vec<&Value> = vec![];
    let mut rest: Vec<&Value> = vec![];
    for e in &exposes {
        let endpoint = e["endpoint"].as_str().map(str::to_string);
        let actuator = match e["type"].as_str().unwrap_or_default() {
            "light" => feature(e, "state").map(|state| {
                Part::Light(Light {
                    state: state.clone(),
                    brightness: feature(e, "brightness").and_then(|f| Some((property(f)?, f["value_max"].as_f64().unwrap_or(254.0)))),
                    color_temp: feature(e, "color_temp").and_then(|f| Some((property(f)?, f["value_min"].as_f64().unwrap_or(153.0), f["value_max"].as_f64().unwrap_or(500.0)))),
                })
            }),
            "switch" => feature(e, "state").map(|f| Part::Switch(f.clone())),
            "cover" => feature(e, "position").and_then(property).map(Part::Cover),
            _ => None,
        };
        if let Some(part) = actuator {
            actuators.push((endpoint, part));
            continue;
        }
        // A lock, a fan, a thermostat: their values, one by one.
        let flat: Vec<&Value> = if e["features"].is_array() { features(e).collect() } else { vec![e] };
        for f in flat {
            let (Some(name), Some(p)) = (f["name"].as_str(), property(f)) else { continue };
            let part = match name {
                "temperature" => Part::Number("temperature", p),
                "humidity" => Part::Number("humidity", p),
                "pressure" => Part::Number("pressure", p),
                "co2" => Part::Number("co2", p),
                "illuminance" => Part::Number("illuminance", p),
                "power" => Part::Number("power", p),
                "energy" => Part::Number("energy_in", p),
                "presence" => Part::Detector("presence", p, false),
                "occupancy" => Part::Detector("motion", p, false),
                "contact" => Part::Detector("open", p, true),
                "water_leak" => Part::Detector("leak", p, false),
                "action" => Part::Buttons(buttons(f["values"].as_array().map(Vec::as_slice).unwrap_or_default())),
                "smoke" | "carbon_monoxide" | "gas" | "vibration" => {
                    alarms.push(f);
                    continue;
                }
                "battery" | "linkquality" => continue,
                _ => {
                    if f["category"].is_null() {
                        rest.push(f);
                    }
                    continue;
                }
            };
            shared.push(part);
        }
    }

    let name = |suffix: Option<&str>| match suffix {
        Some(s) => format!("{topic} {s}"),
        None => topic.to_string(),
    };
    let make = |reference: String, name: String, parts: Vec<Part>| Device { reference, topic: topic.to_string(), name, parts };
    let mut out = vec![];
    // Measures of power and energy go with the actuator they measure.
    let meters = |p: &Part| matches!(p, Part::Number("power" | "energy_in", _));
    if actuators.len() == 1 {
        let mut parts = vec![actuators.remove(0).1];
        parts.extend(shared.iter().filter(|p| meters(p)).cloned());
        shared.retain(|p| !meters(p));
        out.push(make(address.to_string(), name(None), parts));
    } else {
        for (i, (endpoint, part)) in actuators.into_iter().enumerate() {
            let suffix = endpoint.unwrap_or_else(|| (i + 1).to_string());
            out.push(make(format!("{address}/{suffix}"), name(Some(&suffix)), vec![part]));
        }
    }
    if !shared.is_empty() {
        let reference = if out.iter().any(|d| d.reference == address) { format!("{address}/sensors") } else { address.to_string() };
        out.push(make(reference, name(None), shared));
    }
    // A device none of the above describes keeps its plain values.
    let plain = if out.is_empty() { rest } else { vec![] };
    for f in alarms.into_iter().chain(plain) {
        let Some(p) = property(f) else { continue };
        let settable = f["access"].as_u64().unwrap_or(1) & SET != 0;
        let part = match f["type"].as_str() {
            Some("binary") if settable => Part::GenericSwitch(f.clone()),
            Some("enum") if settable => Part::GenericSelect(f.clone()),
            _ => Part::GenericSensor(f.clone()),
        };
        let label = f["label"].as_str().unwrap_or(&p).to_string();
        out.push(make(format!("{address}/{p}"), format!("{topic} · {label}"), vec![part]));
    }
    out
}
