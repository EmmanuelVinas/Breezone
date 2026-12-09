//! Shelly, first generation: HTTP API (`/shelly`, `/settings`, `/status`, `/relay/N`, `/roller/N`,
//! `/light/N`, `/color/0`, `/white/N`), no account and no cloud.
//!
//! Devices made of a `/status` answer:
//! * `relays[N]` → `relay:N` (`switch.relay@1`), with the power and energy of `meters[N]` when the
//!   device measures (1PM, 2.5, Plug, 4Pro);
//! * `emeters` → `emeter:N` per clamp (EM), or `emeters` for the three phases of a 3EM
//!   (`energy.power@1`, `energy.meter@1`);
//! * `rollers[N]` → `roller:N` (`cover.position@1`) when a 2 or 2.5 is in roller mode;
//! * `lights[N]` → `light:N` (Dimmer, Duo, Vintage, Bulb), `color:0` or `white:N` (RGBW2 in colour
//!   or white mode), `light@1`.
//!
//! The devices on batteries (H&T, Door/Window, Flood, Button, Motion) sleep and only speak CoIoT
//! (UDP): shown, but not supported yet.

use crate::Identified;
use breezone_module_sdk::{device, json, DeviceInfo, Map, State, Value};

/// First generation models by `type` of `/shelly`: the name shown, and whether it sleeps on a battery.
const MODELS: &[(&str, &str, bool)] = &[
    ("SHSW-1", "Shelly 1", false),
    ("SHSW-PM", "Shelly 1PM", false),
    ("SHSW-L", "Shelly 1L", false),
    ("SHSW-21", "Shelly 2", false),
    ("SHSW-25", "Shelly 2.5", false),
    ("SHSW-44", "Shelly 4Pro", false),
    ("SHPLG-1", "Shelly Plug", false),
    ("SHPLG2-1", "Shelly Plug", false),
    ("SHPLG-S", "Shelly Plug S", false),
    ("SHPLG-U1", "Shelly Plug US", false),
    ("SHEM", "Shelly EM", false),
    ("SHEM-3", "Shelly 3EM", false),
    ("SHDM-1", "Shelly Dimmer", false),
    ("SHDM-2", "Shelly Dimmer 2", false),
    ("SHRGBW2", "Shelly RGBW2", false),
    ("SHBLB-1", "Shelly Bulb", false),
    ("SHCB-1", "Shelly Bulb RGBW", false),
    ("SHBDUO-1", "Shelly Duo", false),
    ("SHVIN-1", "Shelly Vintage", false),
    ("SHHT-1", "Shelly H&T", true),
    ("SHDW-1", "Shelly Door/Window", true),
    ("SHDW-2", "Shelly Door/Window 2", true),
    ("SHWT-1", "Shelly Flood", true),
    ("SHBTN-1", "Shelly Button1", true),
    ("SHBTN-2", "Shelly Button1", true),
    ("SHMOS-01", "Shelly Motion", true),
    ("SHMOS-02", "Shelly Motion 2", true),
];

/// The models named in the manifest (`models`), the ones that can be driven.
#[cfg(test)]
pub fn driven_models() -> Vec<&'static str> {
    let mut names: Vec<&str> = MODELS.iter().filter(|(.., battery)| !battery).map(|(_, n, _)| *n).collect();
    names.dedup();
    names
}

/// A first generation device: `type` of `/shelly`, no `gen`.
pub fn is_gen1(info: &Value) -> bool {
    info.get("type").and_then(Value::as_str).is_some() && info.get("gen").is_none()
}

/// What a first generation `/shelly` says (its id made of its MAC).
pub fn identify(info: &Value) -> Option<Identified> {
    let kind = info["type"].as_str()?;
    let mac = info["mac"].as_str()?.to_ascii_lowercase();
    let known = MODELS.iter().find(|(t, ..)| *t == kind);
    let model = known.map(|(_, n, _)| n.to_string()).unwrap_or_else(|| format!("Shelly {kind}"));
    let battery = known.is_some_and(|(.., b)| *b);
    let auth = info["auth"].as_bool().unwrap_or(false);
    let note = if battery {
        Some("sur pile : pas encore pris en charge".to_string())
    } else if auth {
        Some("protégé par mot de passe".to_string())
    } else if known.is_none() {
        Some("première génération".to_string())
    } else {
        None
    };
    // "20230913-114008/v1.14.0-gcb84623" → "v1.14.0".
    let firmware = info["fw"].as_str().map(|f| f.rsplit('/').next().unwrap_or(f).split('-').next().unwrap_or(f).to_string());
    Some(Identified { id: format!("shelly-{mac}"), model, note, firmware, supported: !battery && !auth })
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64()
}

fn put(state: &mut State, key: &str, value: Option<f64>) {
    if let Some(v) = value {
        state.insert(key.into(), json!(v));
    }
}

/// Rounded to the Wh.
fn round_kwh(kwh: f64) -> f64 {
    (kwh * 1000.0).round() / 1000.0
}

fn list<'a>(status: &'a Map<String, Value>, key: &str) -> &'a [Value] {
    status.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
}

/// The devices of a first generation device. `settings` gives its mode (`relay` or `roller`,
/// `color` or `white`).
pub fn devices_of(kind: &str, model: &str, settings: &Value, status: &Map<String, Value>) -> Vec<DeviceInfo> {
    let app = model.strip_prefix("Shelly ").unwrap_or(model);
    let mode = settings["mode"].as_str().unwrap_or_default();
    let meters = list(status, "meters");
    let measured = |n: usize| meters.get(n).is_some_and(|m| m.get("power").is_some());
    let numbered = |what: &str, n: usize, count: usize| if count <= 1 { format!("{app} {what}") } else { format!("{app} {what} {}", n + 1) };
    let mut out = vec![];
    let rollers = list(status, "rollers");
    if mode == "roller" && !rollers.is_empty() {
        for n in 0..rollers.len() {
            let mut traits = vec!["cover.position@1"];
            if rollers[n].get("power").is_some() {
                traits.push("energy.power@1");
            }
            out.push(device(format!("roller:{n}"), "cover.position", &traits, numbered("volet", n, rollers.len())));
        }
    } else {
        let relays = list(status, "relays");
        for n in 0..relays.len() {
            let mut traits = vec!["switch.relay@1"];
            if measured(n) {
                traits.extend(["energy.power@1", "energy.meter@1"]);
            }
            out.push(device(format!("relay:{n}"), "switch.relay", &traits, numbered("relais", n, relays.len())));
        }
    }
    let emeters = list(status, "emeters");
    if kind == "SHEM-3" && !emeters.is_empty() {
        out.push(device("emeters".to_string(), "energy.power", &["energy.power@1", "energy.meter@1"], format!("{app} compteur")));
    } else {
        for n in 0..emeters.len() {
            out.push(device(format!("emeter:{n}"), "energy.power", &["energy.power@1", "energy.meter@1"], format!("{app} voie {}", n + 1)));
        }
    }
    let lights = list(status, "lights");
    for n in 0..lights.len() {
        let reference = match (kind, mode) {
            ("SHRGBW2", "color") => format!("color:{n}"),
            ("SHRGBW2", _) => format!("white:{n}"),
            _ => format!("light:{n}"),
        };
        let mut traits = vec!["light@1"];
        if measured(n) {
            traits.extend(["energy.power@1", "energy.meter@1"]);
        }
        out.push(device(reference, "light", &traits, numbered("lumière", n, lights.len())));
    }
    out
}

/// Warmest and coolest white of a model that has one (K).
fn white_range(kind: &str) -> Option<(i64, i64)> {
    match kind {
        "SHBDUO-1" => Some((2700, 6500)),
        "SHBLB-1" | "SHCB-1" => Some((3000, 6500)),
        _ => None,
    }
}

/// State of each device, from a `/status` answer.
pub fn states_of(kind: &str, status: &Map<String, Value>) -> Vec<(String, State)> {
    let mut out = vec![];
    let meters = list(status, "meters");
    let metered = |s: &mut State, n: usize| {
        if let Some(m) = meters.get(n) {
            put(s, "power", num(&m["power"]));
            // Watt-minutes.
            put(s, "energy_in", num(&m["total"]).map(|wm| round_kwh(wm / 60.0 / 1000.0)));
        }
    };
    for (n, r) in list(status, "relays").iter().enumerate() {
        let mut s = State::new();
        if let Some(on) = r["ison"].as_bool() {
            s.insert("on".into(), json!(on));
        }
        metered(&mut s, n);
        out.push((format!("relay:{n}"), s));
    }
    for (n, r) in list(status, "rollers").iter().enumerate() {
        let mut s = State::new();
        // -1 until calibrated: the position is then unknown.
        if let Some(p) = r["current_pos"].as_i64().filter(|p| (0..=100).contains(p)) {
            s.insert("position".into(), json!(p));
        }
        let moving = match r["state"].as_str() {
            Some("open") => "opening",
            Some("close") => "closing",
            _ => "stopped",
        };
        s.insert("moving".into(), json!(moving));
        s.insert("stoppable".into(), json!(true));
        put(&mut s, "power", num(&r["power"]));
        out.push((format!("roller:{n}"), s));
    }
    let emeters = list(status, "emeters");
    let energy = |e: &Value, s: &mut State| {
        put(s, "energy_in", num(&e["total"]).map(|wh| round_kwh(wh / 1000.0)));
        put(s, "energy_out", num(&e["total_returned"]).map(|wh| round_kwh(wh / 1000.0)));
    };
    if kind == "SHEM-3" && !emeters.is_empty() {
        let mut s = State::new();
        let sum = |key: &str| emeters.iter().map(|e| e[key].as_f64()).sum::<Option<f64>>();
        put(&mut s, "power", sum("power").map(|p| (p * 10.0).round() / 10.0));
        for (e, key) in emeters.iter().zip(["power_a", "power_b", "power_c"]) {
            put(&mut s, key, num(&e["power"]));
        }
        put(&mut s, "voltage", num(&emeters[0]["voltage"]));
        put(&mut s, "current", sum("current").map(|c| (c * 100.0).round() / 100.0));
        put(&mut s, "energy_in", sum("total").map(|wh| round_kwh(wh / 1000.0)));
        put(&mut s, "energy_out", sum("total_returned").map(|wh| round_kwh(wh / 1000.0)));
        out.push(("emeters".to_string(), s));
    } else {
        for (n, e) in emeters.iter().enumerate() {
            let mut s = State::new();
            put(&mut s, "power", num(&e["power"]));
            put(&mut s, "voltage", num(&e["voltage"]));
            put(&mut s, "current", num(&e["current"]));
            energy(e, &mut s);
            out.push((format!("emeter:{n}"), s));
        }
    }
    for (n, l) in list(status, "lights").iter().enumerate() {
        let mut s = State::new();
        s.insert("on".into(), json!(l["ison"].as_bool().unwrap_or(false)));
        let color = l["mode"].as_str() == Some("color") || (kind == "SHRGBW2" && l.get("red").is_some());
        if color {
            let c = |k: &str| l[k].as_u64().unwrap_or(0).min(255);
            s.insert("color".into(), json!(format!("#{:02x}{:02x}{:02x}", c("red"), c("green"), c("blue"))));
            if let Some(g) = l["gain"].as_i64() {
                s.insert("brightness".into(), json!(g.clamp(0, 100)));
            }
        } else if let Some(b) = l["brightness"].as_i64() {
            s.insert("brightness".into(), json!(b.clamp(0, 100)));
        }
        if let Some((min, max)) = white_range(kind) {
            if !color {
                if let Some(t) = l["temp"].as_i64() {
                    s.insert("color_temp".into(), json!(t.clamp(min, max)));
                }
            }
            s.insert("color_temp_min".into(), json!(min));
            s.insert("color_temp_max".into(), json!(max));
        }
        if matches!(kind, "SHBLB-1" | "SHCB-1" | "SHRGBW2") {
            s.insert("mode".into(), json!(if color { "color" } else { "white" }));
        }
        metered(&mut s, n);
        let reference = match kind {
            "SHRGBW2" if color => format!("color:{n}"),
            "SHRGBW2" => format!("white:{n}"),
            _ => format!("light:{n}"),
        };
        out.push((reference, s));
    }
    out
}

/// The query of a `light@1` `set` on a first generation light (`endpoint`: light, color or white).
pub fn light_query(kind: &str, endpoint: &str, params: &State) -> Option<String> {
    let mut q: Vec<String> = vec![];
    if let Some(on) = params.get("on").and_then(Value::as_bool) {
        q.push(format!("turn={}", if on { "on" } else { "off" }));
    }
    let color = params.get("color").and_then(Value::as_str).and_then(|c| {
        let h = c.strip_prefix('#')?;
        (h.len() == 6).then(|| (0..3).map(|i| u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).ok()).collect::<Option<Vec<u8>>>()).flatten()
    });
    if let Some(rgb) = &color {
        if endpoint == "light" {
            q.push("mode=color".into());
        }
        q.push(format!("red={}&green={}&blue={}", rgb[0], rgb[1], rgb[2]));
        if params.get("on").is_none() {
            q.push("turn=on".into());
        }
    }
    if let Some(t) = params.get("color_temp").and_then(Value::as_i64) {
        if let Some((min, max)) = white_range(kind) {
            if matches!(kind, "SHBLB-1" | "SHCB-1") {
                q.push("mode=white".into());
            }
            q.push(format!("temp={}", t.clamp(min, max)));
        }
    }
    if let Some(b) = params.get("brightness").and_then(Value::as_i64) {
        // A colour is as bright as its gain.
        let key = if endpoint == "color" || color.is_some() { "gain" } else { "brightness" };
        q.push(format!("{key}={}", b.clamp(0, 100)));
    }
    if let Some(ms) = params.get("transition_ms").and_then(Value::as_i64) {
        q.push(format!("transition={}", ms.clamp(0, 5000)));
    }
    (!q.is_empty()).then(|| q.join("&"))
}
