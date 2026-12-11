//! Netatmo's cloud, through the module's own account: one's app on dev.netatmo.com, its client
//! id and secret, and a refresh token from its "Token generator" with the scopes of the devices
//! (`read_magellan` / `write_magellan` for Legrand, `read_thermostat` / `write_thermostat`,
//! `read_station`, `read_homecoach`, `read_camera` / `access_camera`, `read_presence` /
//! `access_presence`, `read_doorbell` / `access_doorbell`). Breezone renews the access itself
//! (`host::access_token`) and keeps the new refresh token each time. A scope not ticked only
//! leaves its devices out.
//!
//! Legrand Home + Control: what it reads also exists locally for most of it (the shutters through
//! HomeKit), so Breezone keeps one device per real one and uses this module for what the local
//! one lacks (stopping a shutter midway) or does not have at all (the Ecometer). Netatmo's own
//! devices (thermostat and valves, weather station, Home Coach, cameras, door tags) have no local
//! API: they come from here.
//!
//!   GET  /api/homesdata             → {body: {homes: [{id, name, rooms: [{id, name, module_ids}],
//!                                       modules: [{id, type, name, bridge, room_id}], therm_setpoint_default_duration}]}}
//!   GET  /api/homestatus?home_id=…  → {body: {home: {modules: [{id, current_position, on, power,
//!                                       temperature, humidity, co2, noise, pressure, wind_strength,
//!                                       sum_rain_24, battery_state, monitoring, vpn_url, status…}],
//!                                       rooms: [{id, therm_measured_temperature, therm_setpoint_temperature,
//!                                       therm_setpoint_mode, heating_power_request, reachable}]}}}
//!   POST /api/setstate {home: {id, modules: [{id, bridge, target_position | on | brightness}]}}
//!        target_position -1 stops a Legrand shutter where it is; `rooms: [{id, therm_setpoint_mode…}]`
//!        sets the heating of a room driven by an OpenTherm or Smarther thermostat.
//!   POST /api/setroomthermpoint (home_id, room_id, mode=manual|home|off, temp, endtime): the
//!        heating of a room with a Netatmo thermostat or valves.
//!   GET  /api/getevents?home_id=…&size=… → {body: {home: {events: [{type, time, module_id, subevents}]}}}
//!   GET  {vpn_url}/live/snapshot_720.jpg: what a camera sees now.
//!   {vpn_url}/live/files/high/index.m3u8: its live video in HLS, for the indoor camera (NACamera)
//!                                       and the first Presence (NOC); the newer ones speak WebRTC only.
//!   POST /api/getmeasure (device_id, module_id, scale=30min, type=sum_energy_elec…, date_begin, date_end)
//!        → {body: [{beg_time, step_time, value: [[Wh…], …]}]}: what the lines of an Ecometer (NLE)
//!        used, by half hour. Their status has no power: the power given is the mean of the last
//!        half hours told, with their end and length (`measured_at`, `measured_over`): Legrand
//!        tells them an hour or so late, and Breezone writes their history at their time.

use breezone_module_sdk::{host, json, module, Described, DeviceInfo, Driver, Error, HardwareRoom, Map, Picture, Result, Service, State, Value};
use std::cell::RefCell;
use std::collections::HashMap;

const NETATMO: &str = "https://api.netatmo.com";
/// The lines of an Ecometer are read again this often: Legrand tells them by half hour, late.
const LINES_EVERY: i64 = 600;
/// What Legrand's Ecometer measures (its older API), all tariffs.
const ECOMETER_TYPES: &str = "sum_energy_elec,sum_energy_elec$0,sum_energy_elec$1,sum_energy_elec$2";
/// A camera shows a motion this long after Netatmo told it.
const MOTION_FOR: i64 = 90;
/// A manual setpoint lasts this long when the home does not say (minutes, Netatmo's default).
const DEFAULT_DURATION_MIN: i64 = 180;
/// The cameras whose live video is an HLS playlist at their `vpn_url`.
const HLS_CAMERAS: &[&str] = &["NACamera", "NOC"];
/// The modules of a room's heating.
const HEATING: &[&str] = &["NATherm1", "NRV", "OTM", "BNS"];
/// The modes of a room of pilot-wire radiators (`climate.heater`), with Netatmo's (setpoint mode, order).
const PILOT_WIRE: &[(&str, &str, &str)] = &[
    ("schedule", "home", ""),
    ("comfort", "manual", "comfort"),
    ("comfort_1", "manual", "comfort_1"),
    ("comfort_2", "manual", "comfort_2"),
    ("eco", "manual", "away"),
    ("frost", "hg", "frost_guard"),
    ("off", "hg", "stand_by"),
];

/// One measure of a weather module, shown as a sensor of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Reading {
    Noise,
    Wind,
    Gust,
    WindAngle,
    RainHour,
    RainDay,
}

impl Reading {
    /// (end of the reference, field of the status, unit, end of the name).
    fn parts(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Reading::Noise => ("noise", "noise", "dB", "bruit"),
            Reading::Wind => ("wind", "wind_strength", "km/h", "vent"),
            Reading::Gust => ("gust", "gust_strength", "km/h", "rafales"),
            Reading::WindAngle => ("wind_angle", "wind_angle", "°", "direction du vent"),
            Reading::RainHour => ("rain_1h", "sum_rain_1", "mm", "pluie sur une heure"),
            Reading::RainDay => ("rain_24h", "sum_rain_24", "mm", "pluie sur 24 h"),
        }
    }
}

/// What a module of Netatmo is, for Breezone.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Cover,
    Light {
        dimmable: bool,
    },
    Relay,
    /// Measures only (the lines of an Ecometer, a meter).
    Power,
    /// The heating of a room: its thermostat or valves.
    Climate {
        /// Set by `setroomthermpoint` (Netatmo's thermostat and valves), else by `setstate`.
        thermpoint: bool,
    },
    /// A weather station's module or a Home Coach: temperature, humidity, CO₂, pressure.
    Weather,
    Reading(Reading),
    Camera {
        doorbell: bool,
    },
    /// A door tag of the indoor camera.
    DoorTag,
    /// The pilot-wire radiators of a room (Legrand's cable outlets): their order.
    PilotWire,
    /// A smoke alarm: what it detects comes from its events.
    Smoke,
    /// A carbon monoxide alarm, the same way.
    CarbonMonoxide,
    /// The floodlight of an outdoor camera.
    Floodlight,
}

/// The kind of a module from its type; `None`: nothing to show (a gateway, a remote…) unless its
/// status measures a power. The heating is shown by room, not by module.
fn kind_of(module_type: &str) -> Option<Kind> {
    match module_type {
        "NLV" | "NLLV" | "NLIV" | "NBR" | "NBO" | "NBS" | "Z3V" | "NLJ" => Some(Kind::Cover),
        "NLF" | "NLFN" | "NLFE" => Some(Kind::Light { dimmable: true }),
        "NLL" | "NLIS" | "NLPT" => Some(Kind::Light { dimmable: false }),
        "NLP" | "NLPM" | "NLPO" | "NLPD" | "NLC" | "NLM" | "NLAO" => Some(Kind::Relay),
        "NLE" | "NLPC" => Some(Kind::Power),
        "NAMain" | "NAModule1" | "NAModule4" | "NHC" => Some(Kind::Weather),
        "NACamera" | "NPC" | "NOC" | "NOC2" => Some(Kind::Camera { doorbell: false }),
        "NDB" => Some(Kind::Camera { doorbell: true }),
        "NACamDoorTag" => Some(Kind::DoorTag),
        "NSD" => Some(Kind::Smoke),
        "NCO" => Some(Kind::CarbonMonoxide),
        _ => None,
    }
}

/// The measures a weather module also gives, each as a sensor of its own.
fn readings_of(module_type: &str) -> &'static [Reading] {
    match module_type {
        "NAMain" | "NHC" => &[Reading::Noise],
        "NAModule2" => &[Reading::Wind, Reading::Gust, Reading::WindAngle],
        "NAModule3" => &[Reading::RainHour, Reading::RainDay],
        _ => &[],
    }
}

#[derive(Debug, Clone)]
struct Module {
    home: String,
    /// The module's id, or the room's for the heating.
    id: String,
    name: String,
    bridge: Option<String>,
    kind: Kind,
    /// Its status gives a power: a relay that measures, a meter.
    measures: bool,
    /// A line of an Ecometer: its power comes from its measures by half hour.
    ecometer: bool,
    /// The heating of a room: the modules that drive it (their battery, the boiler).
    members: Vec<String>,
    /// The room it is in, for Netatmo.
    room: Option<String>,
}

impl Module {
    fn new(home: &str, id: &str, name: &str, kind: Kind) -> Self {
        Module { home: home.into(), id: id.into(), name: name.into(), bridge: None, kind, measures: false, ecometer: false, members: vec![], room: None }
    }

    fn reference(&self) -> String {
        match self.kind {
            Kind::Climate { .. } => format!("{}/room:{}", self.home, self.id),
            Kind::PilotWire => format!("{}/room:{}/pilot_wire", self.home, self.id),
            Kind::Reading(r) => format!("{}/{}/{}", self.home, self.id, r.parts().0),
            Kind::Floodlight => format!("{}/{}/floodlight", self.home, self.id),
            _ => format!("{}/{}", self.home, self.id),
        }
    }

    fn info(&self) -> DeviceInfo {
        let (kind, mut traits) = match self.kind {
            Kind::Cover => ("shutter", vec!["cover.position@1"]),
            Kind::Light { .. } => ("light", vec!["light@1"]),
            Kind::Relay => ("switch.relay", vec!["switch.relay@1"]),
            Kind::Power => ("energy.power", vec![]),
            Kind::Climate { .. } => ("thermostat", vec!["climate.zone@1"]),
            Kind::Weather => ("sensor", vec!["environment.sensor@1"]),
            Kind::Reading(_) => ("sensor", vec!["generic.sensor@1"]),
            Kind::Camera { doorbell: true } => ("doorbell", vec!["camera@1"]),
            Kind::Camera { doorbell: false } => ("camera", vec!["camera@1"]),
            Kind::DoorTag => ("contact", vec!["sensor.contact@1"]),
            Kind::PilotWire => ("climate.heater", vec!["climate.heater@1"]),
            Kind::Smoke => ("smoke", vec!["sensor.smoke@1"]),
            Kind::CarbonMonoxide => ("sensor", vec!["generic.sensor@1"]),
            Kind::Floodlight => ("light", vec!["light@1"]),
        };
        if self.measures || self.kind == Kind::Power {
            traits.push("energy.power@1");
        }
        let name = match self.kind {
            Kind::Reading(r) => format!("{} · {}", self.name, r.parts().3),
            Kind::PilotWire => format!("{} · radiateurs", self.name),
            Kind::Floodlight => format!("{} · éclairage", self.name),
            _ => self.name.clone(),
        };
        DeviceInfo { reference: self.reference(), kind: kind.into(), traits: traits.into_iter().map(str::to_string).collect(), name }
    }
}

/// The battery in %, from what Netatmo tells of it.
fn battery(s: &Value) -> Option<i64> {
    match s["battery_state"].as_str()? {
        "max" | "full" => Some(100),
        "high" => Some(75),
        "medium" => Some(50),
        "low" => Some(25),
        "very_low" => Some(10),
        _ => None,
    }
}

/// The mean power of a line over a past period.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Told {
    /// End of the period, and its length (s).
    end: i64,
    over: i64,
    /// W.
    power: f64,
}

/// The mean power of the last whole slots of a `getmeasure` answer, `None` without any: the last
/// one, with those just before it that end after `given` (told together since the last answer),
/// so that no half hour is missed.
fn last_power(body: &Value, now: i64, given: Option<i64>) -> Option<Told> {
    // (start, length, Wh) of each whole slot.
    let mut slots: Vec<(i64, i64, f64)> = vec![];
    for lot in body.as_array().into_iter().flatten() {
        let (Some(beg), Some(step)) = (lot["beg_time"].as_i64(), lot["step_time"].as_i64().or(Some(1800))) else { continue };
        for (i, values) in lot["value"].as_array().into_iter().flatten().enumerate() {
            let start = beg - step / 2 + i as i64 * step;
            let wh: Vec<f64> = values.as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
            if wh.is_empty() || start + step > now || step <= 0 {
                continue;
            }
            slots.push((start, step, wh.iter().sum()));
        }
    }
    slots.sort_by_key(|s| s.0);
    let &(start, step, wh) = slots.last()?;
    let end = start + step;
    let (mut from, mut energy) = (start, wh);
    for &(s, len, wh) in slots.iter().rev().skip(1) {
        if s + len != from || given.is_none_or(|g| s + len <= g) {
            break;
        }
        (from, energy) = (s, energy + wh);
    }
    Some(Told { end, over: end - from, power: energy * 3600.0 / (end - from) as f64 })
}

/// The state of a module as its trait says it, from its status. `None`: none to show (a door
/// tag that does not know).
fn state_of(m: &Module, s: &Value) -> Option<State> {
    let mut out = Map::new();
    let num = |k: &str| s[k].as_f64();
    match m.kind {
        Kind::Cover => {
            let position = num("current_position").map(|p| p.clamp(0.0, 100.0).round() as i64);
            let target = num("target_position").filter(|t| *t >= 0.0).map(|t| t.clamp(0.0, 100.0).round() as i64);
            if let Some(p) = position {
                out.insert("position".into(), json!(p));
                let moving = match target {
                    Some(t) if t > p => "opening",
                    Some(t) if t < p => "closing",
                    _ => "stopped",
                };
                out.insert("moving".into(), json!(moving));
            }
            if let Some(t) = target {
                out.insert("target".into(), json!(t));
            }
            out.insert("stoppable".into(), json!(true));
        }
        Kind::Light { dimmable } => {
            out.insert("on".into(), json!(s["on"].as_bool().unwrap_or(false)));
            if dimmable {
                if let Some(b) = num("brightness") {
                    out.insert("brightness".into(), json!(b.round() as i64));
                }
            }
        }
        Kind::Relay => {
            out.insert("on".into(), json!(s["on"].as_bool().unwrap_or(false)));
        }
        // Their state comes from the room or from the events.
        Kind::Power | Kind::Climate { .. } | Kind::PilotWire | Kind::Smoke | Kind::CarbonMonoxide => {}
        Kind::Floodlight => {
            out.insert("on".into(), json!(s["floodlight"].as_str() == Some("on")));
        }
        Kind::Weather => {
            for (field, key) in [("temperature", "temperature"), ("humidity", "humidity"), ("pressure", "pressure"), ("co2", "co2")] {
                if let Some(v) = num(key) {
                    out.insert(field.into(), json!(v));
                }
            }
            if let Some(b) = battery(s) {
                out.insert("battery".into(), json!(b));
            }
        }
        Kind::Reading(r) => {
            let (_, key, unit, _) = r.parts();
            out.insert("value".into(), json!(num(key)?));
            out.insert("unit".into(), json!(unit));
        }
        Kind::Camera { .. } => {
            // A camera whose monitoring is off films nothing: it shows as offline.
            let online = s["vpn_url"].as_str().is_some_and(|u| !u.is_empty()) && s["monitoring"].as_str() != Some("off");
            out.insert("online".into(), json!(online));
            out.insert("motion".into(), json!(false));
            out.insert("live".into(), json!(online && HLS_CAMERAS.contains(&s["type"].as_str().unwrap_or_default())));
        }
        Kind::DoorTag => {
            let open = match s["status"].as_str() {
                Some("open") => true,
                Some("closed") => false,
                _ => return None,
            };
            out.insert("open".into(), json!(open));
            if let Some(b) = battery(s) {
                out.insert("battery".into(), json!(b));
            }
        }
    }
    if let Some(p) = num("power") {
        out.insert("power".into(), json!(p));
    }
    Some(out)
}

/// The heating of a room, from its status and those of its modules. `None`: the room is not
/// reached.
fn room_state(room: &Value, members: &[&Value]) -> Option<State> {
    if room["reachable"].as_bool() == Some(false) {
        return None;
    }
    let mut out = Map::new();
    let mode = room["therm_setpoint_mode"].as_str().unwrap_or("schedule");
    let on = mode != "off";
    out.insert("on".into(), json!(on));
    out.insert("mode".into(), json!(if on { "heating" } else { "stop" }));
    if let Some(t) = room["therm_measured_temperature"].as_f64() {
        out.insert("room_temp".into(), json!(t));
    }
    if let Some(t) = room["therm_setpoint_temperature"].as_f64() {
        out.insert("setpoint".into(), json!(t));
    }
    let demand = room["heating_power_request"].as_f64().is_some_and(|p| p > 0.0) || members.iter().any(|m| m["boiler_status"].as_bool() == Some(true));
    out.insert("demand".into(), json!(demand));
    if let Some(b) = members.iter().filter_map(|m| battery(m)).min() {
        out.insert("battery".into(), json!(b));
    }
    Some(out)
}

/// The mode of a room of pilot-wire radiators. `None`: the room is not reached.
fn pilot_wire_state(room: &Value) -> Option<State> {
    if room["reachable"].as_bool() == Some(false) {
        return None;
    }
    let mode = room["therm_setpoint_mode"].as_str().unwrap_or("home");
    let order = room["therm_setpoint_fp"].as_str().unwrap_or_default();
    let shown = match mode {
        "home" | "schedule" => "schedule",
        _ => PILOT_WIRE.iter().find(|(_, _, o)| !o.is_empty() && *o == order).map_or("schedule", |(s, ..)| *s),
    };
    let modes: Vec<&str> = PILOT_WIRE.iter().map(|(s, ..)| *s).collect();
    let mut out = Map::new();
    out.insert("mode".into(), json!(shown));
    out.insert("modes".into(), json!(modes));
    if let Some(t) = room["therm_measured_temperature"].as_f64() {
        out.insert("room_temp".into(), json!(t));
    }
    Some(out)
}

/// What the smoke and carbon monoxide alarms last told, by module: (detected, time). Netatmo
/// tells it only in events: `smoke` (sub_type 1 detected, 0 cleared) and `co_detected` (sub_type
/// 0 cleared, above: a pre-alarm or an alarm).
fn alarm_events(events: &Value) -> HashMap<String, (bool, i64)> {
    let mut out: HashMap<String, (bool, i64)> = HashMap::new();
    for e in events.as_array().into_iter().flatten() {
        let (Some(id), Some(at)) = (e["module_id"].as_str().or_else(|| e["device_id"].as_str()), e["time"].as_i64()) else { continue };
        let detected = match (e["type"].as_str(), e["sub_type"].as_i64()) {
            (Some("smoke"), sub) => sub != Some(0),
            (Some("co_detected"), sub) => sub.unwrap_or(1) > 0,
            _ => continue,
        };
        if out.get(id).is_none_or(|(_, t)| at > *t) {
            out.insert(id.to_string(), (detected, at));
        }
    }
    out
}

/// What an event of a camera says, in a few words; `None`: not something seen (a connection, a
/// restart…).
fn event_label(e: &Value) -> Option<&'static str> {
    let kind = match e["type"].as_str()? {
        // An outdoor camera tells what it saw in its sub-events.
        "outdoor" => e["subevents"].as_array().and_then(|s| s.first()).and_then(|s| s["type"].as_str()).unwrap_or("movement"),
        t => t,
    };
    Some(match kind {
        "movement" => "Mouvement",
        "person" | "human" => "Personne",
        "animal" => "Animal",
        "vehicle" => "Véhicule",
        "incoming_call" => "Sonnette",
        "accepted_call" => "Appel décroché",
        "missed_call" => "Appel manqué",
        _ => return None,
    })
}

/// The last event seen by each camera: (label, time, motion).
fn last_events(events: &Value) -> HashMap<String, (&'static str, i64, bool)> {
    let mut out: HashMap<String, (&'static str, i64, bool)> = HashMap::new();
    for e in events.as_array().into_iter().flatten() {
        let (Some(id), Some(at), Some(label)) = (e["module_id"].as_str(), e["time"].as_i64(), event_label(e)) else { continue };
        let motion = !e["type"].as_str().is_some_and(|t| t.ends_with("_call"));
        if out.get(id).is_none_or(|(_, t, _)| at > *t) {
            out.insert(id.to_string(), (label, at, motion));
        }
    }
    out
}

/// What the diagnostic may show: the shape of the homes, without who lives there, where, nor the
/// cameras' addresses.
fn scrub(v: &Value) -> Value {
    match v {
        Value::Object(o) => Value::Object(
            o.iter()
                .filter(|(k, _)| !matches!(k.as_str(), "persons" | "coordinates" | "vpn_url" | "local_url" | "place" | "name" | "station_name" | "home_name"))
                .map(|(k, v)| (k.clone(), scrub(v)))
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(scrub).collect()),
        other => other.clone(),
    }
}

fn unreachable(e: impl std::fmt::Display) -> Error {
    Error::Unreachable(format!("Netatmo: {e}"))
}

/// A call to Netatmo with the account's access: its answer, or what Netatmo says went wrong.
fn call(method: &str, path: &str, content_type: Option<&str>, body: Option<&[u8]>) -> Result<Value> {
    let token = host::access_token()?;
    let auth = format!("Bearer {token}");
    let mut headers = vec![("Authorization", auth.as_str())];
    if let Some(c) = content_type {
        headers.push(("Content-Type", c));
    }
    let a = host::request(method, &format!("{NETATMO}{path}"), &headers, body, 20_000)?;
    let v: Value = a.json().unwrap_or(Value::Null);
    if !(200..300).contains(&a.status) {
        return Err(unreachable(v["error"]["message"].as_str().map(str::to_string).unwrap_or_else(|| format!("HTTP {}", a.status))));
    }
    Ok(v)
}

fn get(path: &str) -> Result<Value> {
    call("GET", path, None, None)
}

fn form(path: &str, fields: &[(&str, String)]) -> Result<Value> {
    let body = fields.iter().map(|(k, v)| format!("{k}={}", v.replace('%', "%25").replace(':', "%3A").replace('&', "%26"))).collect::<Vec<_>>().join("&");
    call("POST", path, Some("application/x-www-form-urlencoded"), Some(body.as_bytes()))
}

/// The modules of a home, and how long a manual setpoint lasts there (minutes).
fn modules_of(home: &Value, status: &[Value]) -> Vec<Module> {
    let Some(home_id) = home["id"].as_str() else { return vec![] };
    let measures = |id: &str| status.iter().any(|m| m["id"].as_str() == Some(id) && m["power"].is_number());
    let modules: Vec<&Value> = home["modules"].as_array().into_iter().flatten().collect();
    let type_of = |id: &str| modules.iter().find(|m| m["id"].as_str() == Some(id)).and_then(|m| m["type"].as_str()).unwrap_or_default();
    let room_of = |id: &str| {
        home["rooms"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|r| r["module_ids"].as_array().is_some_and(|ids| ids.iter().any(|x| x.as_str() == Some(id))))
            .and_then(|r| r["id"].as_str())
    };
    let mut out = vec![];
    for m in &modules {
        let (Some(id), Some(t)) = (m["id"].as_str(), m["type"].as_str()) else { continue };
        let name = m["name"].as_str().unwrap_or(id);
        let room = m["room_id"].as_str().or_else(|| room_of(id)).map(str::to_string);
        // A cable outlet feeding a radiator is shown with its room's pilot wire, not as a relay.
        if t == "NLC" && m["appliance_type"].as_str() == Some("radiator") {
            continue;
        }
        // A module of a type not known here still counts when it measures a power.
        if let Some(kind) = kind_of(t).or_else(|| measures(id).then_some(Kind::Power)) {
            out.push(Module {
                bridge: m["bridge"].as_str().map(str::to_string),
                measures: measures(id),
                ecometer: t == "NLE" && !measures(id),
                room: room.clone(),
                ..Module::new(home_id, id, name, kind)
            });
        }
        for r in readings_of(t) {
            out.push(Module { room: room.clone(), ..Module::new(home_id, id, name, Kind::Reading(*r)) });
        }
        if matches!(t, "NOC" | "NOC2") {
            out.push(Module { room: room.clone(), ..Module::new(home_id, id, name, Kind::Floodlight) });
        }
    }
    // An OpenTherm or Smarther thermostat in the home: its rooms are set through `setstate`.
    let other_thermostat = modules.iter().any(|m| matches!(m["type"].as_str(), Some("OTM" | "BNS")));
    for room in home["rooms"].as_array().into_iter().flatten() {
        let Some(room_id) = room["id"].as_str() else { continue };
        let radiators = room["module_ids"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .any(|id| modules.iter().any(|m| m["id"].as_str() == Some(id) && m["type"].as_str() == Some("NLC") && m["appliance_type"].as_str() == Some("radiator")));
        if radiators {
            out.push(Module { room: Some(room_id.to_string()), ..Module::new(home_id, room_id, room["name"].as_str().unwrap_or(room_id), Kind::PilotWire) });
        }
        let members: Vec<String> =
            room["module_ids"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|id| HEATING.contains(&type_of(id))).map(str::to_string).collect();
        if members.is_empty() {
            continue;
        }
        let thermpoint = members.iter().any(|id| type_of(id) == "NATherm1") || (members.iter().any(|id| type_of(id) == "NRV") && !other_thermostat);
        out.push(Module { members, room: Some(room_id.to_string()), ..Module::new(home_id, room_id, room["name"].as_str().unwrap_or(room_id), Kind::Climate { thermpoint }) });
    }
    out
}

pub struct Netatmo {
    /// The modules of every home, read again at each `describe`.
    modules: RefCell<Vec<Module>>,
    /// How long a manual setpoint lasts in each home (minutes).
    durations: RefCell<HashMap<String, i64>>,
    /// The power of the lines of the Ecometer, and when they were read.
    lines: RefCell<(Option<i64>, HashMap<String, Told>)>,
    /// Where each camera answers (its `vpn_url`), from the last status.
    cameras: RefCell<HashMap<String, String>>,
    /// What each smoke or carbon monoxide alarm last told: (detected, time), by reference. Kept,
    /// as the events Netatmo gives back are only the last ones of the home.
    alarms: RefCell<HashMap<String, (bool, i64)>>,
}

impl Netatmo {
    fn status(&self, home: &str) -> Result<Value> {
        Ok(get(&format!("/api/homestatus?home_id={home}"))?["body"]["home"].clone())
    }

    fn modules(&self) -> Result<Vec<Module>> {
        if self.modules.borrow().is_empty() {
            return self.load();
        }
        Ok(self.modules.borrow().clone())
    }

    /// Reads the homes and their modules again (and which ones measure a power).
    fn load(&self) -> Result<Vec<Module>> {
        let data = get("/api/homesdata")?;
        let mut out = vec![];
        for home in data["body"]["homes"].as_array().into_iter().flatten() {
            let Some(home_id) = home["id"].as_str() else { continue };
            let status = self.status(home_id).ok().and_then(|h| h["modules"].as_array().cloned()).unwrap_or_default();
            out.extend(modules_of(home, &status));
            self.durations.borrow_mut().insert(home_id.to_string(), home["therm_setpoint_default_duration"].as_i64().unwrap_or(DEFAULT_DURATION_MIN));
        }
        *self.modules.borrow_mut() = out.clone();
        Ok(out)
    }

    /// The power of each line of the Ecometer, read again when it is old.
    fn lines(&self, modules: &[Module]) -> HashMap<String, Told> {
        let now = host::now();
        if self.lines.borrow().0.is_some_and(|t| now - t < LINES_EVERY) {
            return self.lines.borrow().1.clone();
        }
        let given: HashMap<String, i64> = self.lines.borrow().1.iter().map(|(k, t)| (k.clone(), t.end)).collect();
        let mut out = HashMap::new();
        for m in modules.iter().filter(|m| m.ecometer) {
            let form = format!(
                "device_id={}&module_id={}&scale=30min&type={}&date_begin={}&date_end={now}",
                m.bridge.as_deref().unwrap_or(&m.id).replace(':', "%3A"),
                m.id.replace(':', "%3A"),
                ECOMETER_TYPES.replace('$', "%24").replace(',', "%2C"),
                now - 4 * 3600
            );
            match call("POST", "/api/getmeasure", Some("application/x-www-form-urlencoded"), Some(form.as_bytes())) {
                Ok(body) => {
                    if let Some(t) = last_power(&body["body"], now, given.get(&m.reference()).copied()) {
                        out.insert(m.reference(), t);
                    }
                }
                Err(e) => host::log("debug", &format!("getmeasure of {}: {e:?}", m.name)),
            }
        }
        *self.lines.borrow_mut() = (Some(now), out.clone());
        out
    }

    /// Gives an order to the pilot-wire radiators of a room, or puts them back on their schedule.
    fn set_pilot_wire(&self, m: &Module, params: &State) -> Result<()> {
        let value = params.get("mode").and_then(Value::as_str).ok_or_else(|| Error::Invalid("`mode` is required".into()))?;
        let (_, mode, order) = PILOT_WIRE.iter().find(|(s, ..)| *s == value).ok_or_else(|| Error::Invalid(format!("{value}: not a mode of the pilot wire")))?;
        let mut room = json!({"id": m.id, "therm_setpoint_mode": mode});
        if !order.is_empty() {
            room["therm_setpoint_fp"] = json!(order);
        }
        if *mode == "manual" {
            let minutes = self.durations.borrow().get(&m.home).copied().unwrap_or(DEFAULT_DURATION_MIN);
            room["therm_setpoint_end_time"] = json!(host::now() + minutes * 60);
        }
        let body = json!({ "home": { "id": m.home, "rooms": [room] } });
        call("POST", "/api/setstate", Some("application/json"), Some(body.to_string().as_bytes())).map(|_| ())
    }

    /// Sets the heating of a room: a setpoint, off, or back to its schedule.
    fn set_room(&self, m: &Module, params: &State) -> Result<()> {
        let Kind::Climate { thermpoint } = m.kind else { return Err(Error::Unsupported("not a room".into())) };
        let setpoint = params.get("setpoint").and_then(Value::as_f64);
        let off = params.get("on").and_then(Value::as_bool) == Some(false) || params.get("mode").and_then(Value::as_str) == Some("stop");
        let back = params.get("on").and_then(Value::as_bool) == Some(true) || params.get("mode").and_then(Value::as_str) == Some("heating");
        let (mode, temp) = match (off, setpoint) {
            (true, _) => ("off", None),
            (false, Some(t)) => ("manual", Some(t.clamp(7.0, 30.0))),
            (false, None) if back => ("home", None),
            _ => return Err(Error::Invalid("nothing to set".into())),
        };
        let minutes = self.durations.borrow().get(&m.home).copied().unwrap_or(DEFAULT_DURATION_MIN);
        let end = host::now() + minutes * 60;
        if thermpoint {
            let mut fields = vec![("home_id", m.home.clone()), ("room_id", m.id.clone()), ("mode", mode.to_string())];
            if let Some(t) = temp {
                fields.push(("temp", t.to_string()));
                fields.push(("endtime", end.to_string()));
            }
            return form("/api/setroomthermpoint", &fields).map(|_| ());
        }
        let mut room = json!({"id": m.id, "therm_setpoint_mode": mode});
        if let Some(t) = temp {
            room["therm_setpoint_temperature"] = json!(t);
            room["therm_setpoint_end_time"] = json!(end);
        }
        let body = json!({ "home": { "id": m.home, "rooms": [room] } });
        call("POST", "/api/setstate", Some("application/json"), Some(body.to_string().as_bytes())).map(|_| ())
    }
}

impl Driver for Netatmo {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Self {
            modules: RefCell::default(),
            durations: RefCell::default(),
            lines: RefCell::new((None, HashMap::new())),
            cameras: RefCell::default(),
            alarms: RefCell::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        let modules = self.load()?;
        Ok(Described { model: "Netatmo · Legrand".into(), firmware: None, devices: modules.iter().map(Module::info).collect(), identity: None })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let modules = self.modules()?;
        let mut homes: Vec<&str> = modules.iter().map(|m| m.home.as_str()).collect();
        homes.dedup();
        let lines = self.lines(&modules);
        let now = host::now();
        let mut out = vec![];
        for home in homes {
            let status = self.status(home)?;
            let list: Vec<Value> = status["modules"].as_array().cloned().unwrap_or_default();
            let of = |id: &str| list.iter().find(|s| s["id"].as_str() == Some(id));
            let has_events = modules.iter().any(|m| m.home == home && matches!(m.kind, Kind::Camera { .. } | Kind::Smoke | Kind::CarbonMonoxide));
            let told = if has_events {
                get(&format!("/api/getevents?home_id={home}&size=30")).map(|e| e["body"]["home"]["events"].clone()).unwrap_or_else(|e| {
                    host::log("debug", &format!("getevents: {e:?}"));
                    Value::Null
                })
            } else {
                Value::Null
            };
            let events = last_events(&told);
            for (id, (detected, at)) in alarm_events(&told) {
                let key = format!("{home}/{id}");
                let mut alarms = self.alarms.borrow_mut();
                if alarms.get(&key).is_none_or(|(_, t)| at > *t) {
                    alarms.insert(key, (detected, at));
                }
            }
            for m in modules.iter().filter(|m| m.home == home) {
                let room = status["rooms"].as_array().into_iter().flatten().find(|r| r["id"].as_str() == Some(m.id.as_str()));
                if m.kind == Kind::PilotWire {
                    if let Some(state) = room.and_then(pilot_wire_state) {
                        out.push((m.reference(), state));
                    }
                    continue;
                }
                if matches!(m.kind, Kind::Smoke | Kind::CarbonMonoxide) {
                    if of(&m.id).is_some_and(|s| s["reachable"].as_bool() == Some(false)) {
                        continue;
                    }
                    let detected = self.alarms.borrow().get(&m.reference()).is_some_and(|(d, _)| *d);
                    let mut state = Map::new();
                    match m.kind {
                        Kind::Smoke => state.insert("smoke".into(), json!(detected)),
                        _ => state.insert("code".into(), json!(if detected { "yes" } else { "no" })),
                    };
                    out.push((m.reference(), state));
                    continue;
                }
                if let Kind::Climate { .. } = m.kind {
                    let members: Vec<&Value> = m.members.iter().filter_map(|id| of(id)).collect();
                    if let Some(state) = room.and_then(|r| room_state(r, &members)) {
                        out.push((m.reference(), state));
                    }
                    continue;
                }
                let Some(s) = of(&m.id) else { continue };
                // A module the gateway does not reach is left without a state: unavailable.
                if s["reachable"].as_bool() == Some(false) {
                    continue;
                }
                let Some(mut state) = state_of(m, s) else { continue };
                if let (false, Some(t)) = (state.contains_key("power"), lines.get(&m.reference())) {
                    state.insert("power".into(), json!(t.power.round()));
                    state.insert("measured_at".into(), json!(t.end));
                    state.insert("measured_over".into(), json!(t.over));
                }
                if let Kind::Camera { .. } = m.kind {
                    match s["vpn_url"].as_str() {
                        Some(url) => self.cameras.borrow_mut().insert(m.reference(), url.to_string()),
                        None => self.cameras.borrow_mut().remove(&m.reference()),
                    };
                    if state["online"] == true {
                        state.insert("image_at".into(), json!(now));
                    }
                    if let Some((label, at, motion)) = events.get(&m.id) {
                        state.insert("last_event".into(), json!(label));
                        state.insert("last_event_at".into(), json!(at));
                        state.insert("motion".into(), json!(*motion && now - at < MOTION_FOR));
                    }
                }
                out.push((m.reference(), state));
            }
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let modules = self.modules()?;
        let m = modules.iter().find(|m| m.reference() == reference).ok_or_else(|| Error::Unsupported(format!("{reference}: unknown module")))?;
        let mut change = Map::new();
        change.insert("id".into(), json!(m.id));
        if let Some(b) = &m.bridge {
            change.insert("bridge".into(), json!(b));
        }
        if m.kind == Kind::Floodlight {
            // Off: back to lighting on a motion, as the Netatmo app leaves it.
            let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("`on` is required".into()))?;
            let body = json!({ "home": { "id": m.home, "modules": [{"id": m.id, "floodlight": if on { "on" } else { "auto" }}] } });
            return call("POST", "/api/setstate", Some("application/json"), Some(body.to_string().as_bytes())).map(|_| ());
        }
        match (trait_name, action) {
            ("climate.zone", "set") => return self.set_room(m, params),
            ("climate.heater", "set") => return self.set_pilot_wire(m, params),
            ("cover.position", "set") => {
                let p = params.get("position").and_then(Value::as_i64).ok_or_else(|| Error::Invalid("`position` is required".into()))?;
                change.insert("target_position".into(), json!(p.clamp(0, 100)));
            }
            ("cover.position", "stop") => {
                change.insert("target_position".into(), json!(-1));
            }
            ("light", "set") | ("switch.relay", "set") => {
                if let Some(on) = params.get("on").and_then(Value::as_bool) {
                    change.insert("on".into(), json!(on));
                }
                if let Some(b) = params.get("brightness").and_then(Value::as_i64) {
                    change.insert("brightness".into(), json!(b.clamp(1, 100)));
                    change.insert("on".into(), json!(true));
                }
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        let body = json!({ "home": { "id": m.home, "modules": [Value::Object(change)] } });
        call("POST", "/api/setstate", Some("application/json"), Some(body.to_string().as_bytes())).map(|_| ())
    }

    fn live_stream(_config: Value, _secret: Option<Value>, reference: &str) -> Result<Value> {
        let (home, id) = reference.split_once('/').ok_or_else(|| Error::Invalid(format!("{reference}: not a camera")))?;
        let n = Netatmo::open(Value::Null, None)?;
        // Only a camera of this account.
        let m = n
            .modules()?
            .into_iter()
            .find(|m| m.reference() == reference && matches!(m.kind, Kind::Camera { .. }))
            .ok_or_else(|| Error::Invalid(format!("{reference}: unknown camera")))?;
        let status = n.status(home)?;
        let s = status["modules"].as_array().into_iter().flatten().find(|x| x["id"].as_str() == Some(id)).ok_or_else(|| unreachable(format!("{}: not in the status", m.name)))?;
        if !HLS_CAMERAS.contains(&s["type"].as_str().unwrap_or_default()) {
            return Err(Error::Unsupported(format!("{}: live video in WebRTC only", m.name)));
        }
        if s["monitoring"].as_str() == Some("off") {
            return Err(unreachable(format!("{}: monitoring is off", m.name)));
        }
        let url = s["vpn_url"].as_str().filter(|u| !u.is_empty()).ok_or_else(|| unreachable(format!("{}: not reached", m.name)))?;
        Ok(json!({"url": format!("{}/live/files/high/index.m3u8", url.trim_end_matches('/'))}))
    }

    fn picture(&self, reference: &str) -> Result<Picture> {
        let url = self.cameras.borrow().get(reference).cloned().ok_or_else(|| Error::Unsupported("the camera is not reached".into()))?;
        let a = host::request("GET", &format!("{}/live/snapshot_720.jpg", url.trim_end_matches('/')), &[], None, 20_000)?;
        if !(200..300).contains(&a.status) {
            return Err(unreachable(format!("picture: HTTP {}", a.status)));
        }
        Ok(Picture { media_type: "image/jpeg".into(), data: a.body })
    }

    /// The rooms of the Netatmo app, with the devices in each.
    fn rooms(&self) -> Result<Vec<HardwareRoom>> {
        let data = get("/api/homesdata")?;
        let modules = self.modules()?;
        let mut out = vec![];
        for home in data["body"]["homes"].as_array().into_iter().flatten() {
            let Some(home_id) = home["id"].as_str() else { continue };
            for room in home["rooms"].as_array().into_iter().flatten() {
                let Some(room_id) = room["id"].as_str() else { continue };
                let references: Vec<String> = modules.iter().filter(|m| m.home == home_id && m.room.as_deref() == Some(room_id)).map(Module::reference).collect();
                if !references.is_empty() {
                    out.push(HardwareRoom { name: room["name"].as_str().unwrap_or(room_id).to_string(), references });
                }
            }
        }
        Ok(out)
    }

    fn diagnostic(&self) -> Result<Value> {
        let data = get("/api/homesdata")?;
        let mut status = Map::new();
        for home in data["body"]["homes"].as_array().into_iter().flatten() {
            if let Some(id) = home["id"].as_str() {
                status.insert(id.into(), scrub(&self.status(id).unwrap_or_default()));
            }
        }
        Ok(json!({ "homes": scrub(&data["body"]["homes"]), "status": status }))
    }
}

/// The account: Netatmo must give an access and the homes it reaches.
pub struct Account;

/// What the account reaches, in a few figures: each home, its rooms and its modules.
fn summary(data: &Value) -> Value {
    let homes: Vec<Value> = data["body"]["homes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(
            |h| json!({"name": h["name"].as_str().unwrap_or_default(), "rooms": h["rooms"].as_array().map_or(0, Vec::len), "modules": h["modules"].as_array().map_or(0, Vec::len)}),
        )
        .collect();
    Value::Array(homes)
}

impl Service for Account {
    /// The homes must answer; what they hold is shown with the account.
    fn check() -> Result<()> {
        let data = get("/api/homesdata")?;
        host::account_update(&json!({"shown": {"homes": summary(&data)}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Netatmo, service: Account);

#[cfg(test)]
mod tests;
