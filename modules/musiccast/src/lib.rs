//! Yamaha MusicCast receivers, amplifiers, sound bars and speakers, on the local network: the
//! Yamaha Extended Control API (`/YamahaExtendedControl/v1`), as `aiomusiccast` (Home Assistant)
//! uses it. Each zone (main, zone 2…) is a device: power, volume, mute, input, what plays.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, module, serde_json, Described, Driver, Error, Found, Result, State, Value};
use serde_json::json;
use std::cell::RefCell;

const TIMEOUT_MS: u32 = 4_000;

#[derive(Clone, Debug)]
struct Zone {
    id: String,
    /// The inputs: id and the name given in the app.
    inputs: Vec<(String, String)>,
}

#[derive(Clone, Debug)]
struct Unit {
    model: String,
    device_id: String,
    firmware: Option<String>,
    name: String,
    zones: Vec<Zone>,
}

pub struct MusicCast {
    host: String,
    device_id: Option<String>,
    unit: RefCell<Option<Unit>>,
}

fn valid_zone(z: &str) -> bool {
    matches!(z, "main" | "zone2" | "zone3" | "zone4")
}

/// What an input is called when the app gave it no name.
fn default_name(id: &str) -> String {
    match id {
        "net_radio" => "Net Radio".into(),
        "server" => "Server".into(),
        "bluetooth" => "Bluetooth".into(),
        "airplay" => "AirPlay".into(),
        "spotify" => "Spotify".into(),
        "tuner" => "Tuner".into(),
        "usb" => "USB".into(),
        "tv" => "TV".into(),
        "optical" => "Optical".into(),
        _ => id.replace('_', " ").to_uppercase(),
    }
}

impl MusicCast {
    fn get(&self, path: &str) -> Result<Value> {
        let a = host::request("GET", &format!("http://{}/YamahaExtendedControl/v1/{path}", self.host), &[], None, TIMEOUT_MS)?;
        if a.status != 200 {
            return Err(Error::Unreachable(format!("MusicCast {}: HTTP {}", self.host, a.status)));
        }
        let v = a.json()?;
        match v["response_code"].as_i64() {
            Some(0) => Ok(v),
            Some(3) | Some(4) => Err(Error::Unsupported(format!("MusicCast: {path} refused"))),
            code => Err(Error::Unreachable(format!("MusicCast {}: code {}", self.host, code.unwrap_or(-1)))),
        }
    }

    fn unit(&self) -> Result<Unit> {
        if let Some(u) = self.unit.borrow().clone() {
            return Ok(u);
        }
        let info = self.get("system/getDeviceInfo")?;
        let device_id = info["device_id"].as_str().unwrap_or_default().to_lowercase();
        if let Some(want) = &self.device_id {
            if !device_id.is_empty() && !want.eq_ignore_ascii_case(&device_id) {
                return Err(Error::Unreachable(format!("another MusicCast answers at {}", self.host)));
            }
        }
        let features = self.get("system/getFeatures")?;
        let names = self.get("system/getNameText").ok();
        let text = |id: &str, list: &str| -> Option<String> {
            names.as_ref()?[list].as_array()?.iter().find(|x| x["id"] == id)?["text"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
        };
        let zones = features["zone"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|z| {
                let id = z["id"].as_str().filter(|z| valid_zone(z))?.to_string();
                let inputs = z["input_list"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(|i| (i.to_string(), text(i, "input_list").unwrap_or_else(|| default_name(i))))
                    .collect();
                Some(Zone { id, inputs })
            })
            .collect();
        let network = self.get("system/getNetworkStatus").ok();
        let model = info["model_name"].as_str().unwrap_or("MusicCast").to_string();
        let name = network.as_ref().and_then(|n| n["network_name"].as_str()).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| model.clone());
        let u = Unit {
            model,
            device_id,
            firmware: info["system_version"].as_f64().map(|v| format!("{v}")).or_else(|| info["system_version"].as_str().map(str::to_string)),
            name,
            zones,
        };
        *self.unit.borrow_mut() = Some(u.clone());
        Ok(u)
    }

    fn zone(&self, reference: &str) -> Result<Zone> {
        self.unit()?.zones.into_iter().find(|z| z.id == reference).ok_or_else(|| Error::Unsupported(format!("{reference}: no such zone")))
    }
}

impl Driver for MusicCast {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default().to_string();
        if host_.is_empty() || !host_.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':')) {
            return Err(Error::Invalid("invalid MusicCast address".into()));
        }
        Ok(MusicCast { host: host_, device_id: config["device_id"].as_str().map(str::to_string), unit: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let u = self.unit()?;
        let devices = u
            .zones
            .iter()
            .map(|z| {
                let name = if z.id == "main" { u.name.clone() } else { format!("{} {}", u.name, z.id.replace("zone", "zone ")) };
                device(z.id.clone(), "media.tv", &["media.tv@1"], name)
            })
            .collect();
        Ok(Described {
            model: format!("Yamaha {}", u.model),
            firmware: u.firmware.clone(),
            identity: (!u.device_id.is_empty()).then(|| format!("musiccast-{}", u.device_id)),
            devices,
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let u = self.unit()?;
        // What the network player plays, asked once for all the zones.
        let mut play: Option<Option<Value>> = None;
        let mut out = vec![];
        for z in &u.zones {
            let st = self.get(&format!("{}/getStatus", z.id))?;
            let on = st["power"] == "on";
            let mut s = State::new();
            s.insert("on".into(), json!(on));
            s.insert("model".into(), json!(format!("Yamaha {}", u.model)));
            let max = st["max_volume"].as_f64().unwrap_or(100.0).max(1.0);
            s.insert("volume".into(), json!((st["volume"].as_f64().unwrap_or_default() * 100.0 / max).round() as i64));
            s.insert("muted".into(), json!(st["mute"].as_bool().unwrap_or(false)));
            let input = st["input"].as_str().unwrap_or_default();
            if let Some((_, name)) = z.inputs.iter().find(|(id, _)| id == input) {
                s.insert("input".into(), json!(name));
            }
            s.insert("inputs".into(), json!(z.inputs.iter().map(|(_, n)| n.clone()).collect::<Vec<_>>()));
            let net = !matches!(input, "" | "tuner" | "tv" | "optical" | "coaxial" | "hdmi" | "aux" | "line_cd" | "phono")
                && !input.starts_with("hdmi")
                && !input.starts_with("av")
                && !input.starts_with("audio");
            if on && net {
                let p = play.get_or_insert_with(|| self.get("netusb/getPlayInfo").ok());
                if let Some(p) = p.as_ref().filter(|p| p["input"] == input) {
                    let playing = p["playback"] == "play";
                    s.insert("playing".into(), json!(playing));
                    let track = p["track"].as_str().unwrap_or_default().trim();
                    let artist = p["artist"].as_str().unwrap_or_default().trim();
                    let title = match (track.is_empty(), artist.is_empty()) {
                        (false, false) => format!("{track} — {artist}"),
                        (false, true) => track.to_string(),
                        _ => p["album"].as_str().unwrap_or_default().trim().to_string(),
                    };
                    if !title.is_empty() {
                        s.insert("title".into(), json!(title));
                    }
                }
            }
            out.push((z.id.clone(), s));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if trait_name != "media.tv" {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        let z = self.zone(reference)?;
        let id = &z.id;
        match action {
            "set" => {
                let mut done = false;
                if let Some(on) = params.get("on").and_then(Value::as_bool) {
                    self.get(&format!("{id}/setPower?power={}", if on { "on" } else { "standby" }))?;
                    done = true;
                }
                if let Some(v) = params.get("volume").and_then(Value::as_f64) {
                    let st = self.get(&format!("{id}/getStatus"))?;
                    let max = st["max_volume"].as_f64().unwrap_or(100.0);
                    self.get(&format!("{id}/setVolume?volume={}", (v.clamp(0.0, 100.0) * max / 100.0).round() as i64))?;
                    done = true;
                }
                if let Some(m) = params.get("muted").and_then(Value::as_bool) {
                    self.get(&format!("{id}/setMute?enable={m}"))?;
                    done = true;
                }
                if !done {
                    return Err(Error::Invalid("nothing to change".into()));
                }
            }
            "select_input" => {
                let wanted = params.get("input").and_then(Value::as_str).unwrap_or_default();
                let (input, _) = z.inputs.iter().find(|(i, n)| n.eq_ignore_ascii_case(wanted) || i == wanted).ok_or_else(|| Error::Invalid(format!("{wanted}: no such input")))?;
                self.get(&format!("{id}/setInput?input={input}"))?;
            }
            "key" => match params.get("key").and_then(Value::as_str).unwrap_or_default() {
                "play_pause" => {
                    let p = self.get("netusb/getPlayInfo")?;
                    self.get(&format!("netusb/setPlayback?playback={}", if p["playback"] == "play" { "pause" } else { "play" }))?;
                }
                "volume_up" => drop(self.get(&format!("{id}/setVolume?volume=up"))?),
                "volume_down" => drop(self.get(&format!("{id}/setVolume?volume=down"))?),
                "mute" => {
                    let st = self.get(&format!("{id}/getStatus"))?;
                    self.get(&format!("{id}/setMute?enable={}", !st["mute"].as_bool().unwrap_or(false)))?;
                }
                "right" | "channel_up" => drop(self.get("netusb/setPlayback?playback=next")?),
                "left" | "channel_down" => drop(self.get("netusb/setPlayback?playback=previous")?),
                k => return Err(Error::Unsupported(format!("MusicCast: key {k}"))),
            },
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let me = MusicCast { host: host_.to_string(), device_id: None, unit: RefCell::default() };
        let info = me.get("system/getDeviceInfo").ok()?;
        let device_id = info["device_id"].as_str()?.to_lowercase();
        let model = info["model_name"].as_str().map(|m| format!("Yamaha {m}")).unwrap_or_else(|| "Yamaha MusicCast".into());
        Some(Found { model, device_id: Some(device_id), ..Found::default() })
    }
}

module!(MusicCast);
