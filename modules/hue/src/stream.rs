//! The real-time stream of an entertainment area (`light.show@1`): the bridge takes 25 frames a
//! second over DTLS (its Entertainment API, version 1: the area is a group of `/groups`, its lights
//! addressed by their number). The frames are worked out here, at each beat of a `tick://`
//! subscription, from what the area was asked to show: a colour, a brightness, an effect, and for
//! « with the music » the loudness profile of the song a speaker plays, followed along its position:
//! slow, the lamps pulse with it; medium and fast, its hits move the lamps through the colours of a
//! palette (the colours asked, else around the colour), and fast, the lamps take turns and the
//! loudest hits flash white. Several colours asked, the lamps share them in any effect.
//!
//! The stream needs a key of its own (`clientkey`), which the bridge gives only to an app that
//! asks for it when its button is pressed: the action `link`. It is kept in the store.

use super::*;

/// A frame every 40 ms: 25 a second, what the bridge takes at most.
pub const FRAME_MS: u32 = 40;
/// The bridge's port for the stream.
const STREAM_PORT: u16 = 2100;

/// The key of the stream: the app's name on the bridge (`username`, the identity of DTLS) and its
/// `clientkey` (the shared secret, in hexadecimal).
#[derive(Debug, Clone, PartialEq)]
pub struct StreamKey {
    pub user: String,
    pub clientkey: String,
}

impl StreamKey {
    pub fn load() -> Option<StreamKey> {
        let v: Value = breezone_module_sdk::serde_json::from_slice(&host::store_get("stream")?).ok()?;
        Some(StreamKey { user: v["user"].as_str()?.to_string(), clientkey: v["clientkey"].as_str()?.to_string() })
    }

    fn save(&self) {
        host::store_set("stream", Some(json!({"user": self.user, "clientkey": self.clientkey}).to_string().as_bytes()));
    }

    fn psk(&self) -> Option<Vec<u8>> {
        let h = self.clientkey.trim();
        (h.len().is_multiple_of(2) && !h.is_empty()).then_some(())?;
        (0..h.len()).step_by(2).map(|i| u8::from_str_radix(&h[i..i + 2], 16).ok()).collect()
    }
}

/// `link`: asks the bridge for the key of the stream; it gives it in the 30 seconds after its
/// button is pressed (else the error tells to press it: the page asks again until then).
pub fn link(host_: &str) -> Result<()> {
    let ask = json!({"devicetype": "breezone#stream", "generateclientkey": true}).to_string();
    let answer = answer_json(&host::request("POST", &format!("http://{host_}/api"), &[("Content-Type", "application/json")], Some(ask.as_bytes()), 5000)?)?;
    let ok = &answer[0]["success"];
    if let (Some(user), Some(clientkey)) = (ok["username"].as_str(), ok["clientkey"].as_str()) {
        StreamKey { user: user.into(), clientkey: clientkey.into() }.save();
        return Ok(());
    }
    match answer[0]["error"]["type"].as_i64() {
        Some(101) => Err(Error::Invalid("press the round button of the Hue bridge".into())),
        _ => Err(Error::Unreachable(answer[0]["error"]["description"].as_str().unwrap_or("unexpected answer").to_string())),
    }
}

/// What an area is asked to show.
#[derive(Debug, Clone, PartialEq)]
pub struct Show {
    pub rgb: [f64; 3],
    /// Other colours, mixed over the lamps with the first (none: the colour alone).
    pub others: Vec<[f64; 3]>,
    /// 0 to 1.
    pub brightness: f64,
    pub effect: String,
    pub speed: String,
    pub url: Option<String>,
    /// The song's position at `at_ms` (the server's clock; 0 when not told: the time it is asked).
    pub position_ms: i64,
    pub at_ms: i64,
    /// The lights wait that long after the sound (the speaker plays a little late): positive, the
    /// frames show the song that much earlier.
    pub offset_ms: i64,
}

impl Show {
    pub fn from_params(params: &State) -> Result<Show> {
        let text = |k: &str| params.get(k).and_then(Value::as_str).map(str::to_string);
        let int = |k: &str| params.get(k).and_then(Value::as_i64);
        let rgb = text("color").as_deref().and_then(rgb_of).ok_or_else(|| Error::Invalid("`color`: #rrggbb expected".into()))?;
        let effect = text("effect")
            .filter(|e| ["fixed", "breathe", "cycle", "beat"].contains(&e.as_str()))
            .ok_or_else(|| Error::Invalid("`effect`: fixed, breathe, cycle or beat".into()))?;
        let others = params.get("colors").and_then(Value::as_array).map(|a| a.iter().filter_map(|c| rgb_of(c.as_str()?)).take(7).collect()).unwrap_or_default();
        Ok(Show {
            rgb,
            others,
            brightness: int("brightness").unwrap_or(100).clamp(1, 100) as f64 / 100.0,
            effect,
            speed: text("speed").unwrap_or_else(|| "medium".into()),
            // A song this server serves: its address, or its path (a browser plays it).
            url: text("url").filter(|u| u.starts_with("http") || u.starts_with("/media/")),
            position_ms: int("position_ms").unwrap_or(0).max(0),
            at_ms: int("at_ms").unwrap_or(0),
            offset_ms: int("offset_ms").unwrap_or(0).clamp(-1000, 1000),
        })
    }

    /// Where the song is at `now_ms`, as the lights show it.
    fn song_ms(&self, now_ms: i64) -> i64 {
        self.position_ms + (now_ms - self.at_ms) - self.offset_ms
    }
}

/// "#ff8800" → its red, green and blue, 0 to 1.
pub fn rgb_of(hex: &str) -> Option<[f64; 3]> {
    let h = hex.strip_prefix('#').unwrap_or(hex);
    if h.len() != 6 {
        return None;
    }
    let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok().map(|v| v as f64 / 255.0);
    Some([c(0)?, c(2)?, c(4)?])
}

/// A colour turned around the colour wheel by `degrees`.
pub fn turn(rgb: [f64; 3], degrees: f64) -> [f64; 3] {
    let [r, g, b] = rgb;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    if d <= 0.0 {
        return rgb;
    }
    let h = if max == r {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let (s, v) = (d / max, max);
    let h = (h + degrees).rem_euclid(360.0);
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h / 60.0) as i64 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [r + m, g + m, b + m]
}

/// How long one breath or one sway takes, by speed.
fn period_ms(speed: &str) -> f64 {
    match speed {
        "slow" => 12_000.0,
        "fast" => 3_000.0,
        _ => 6_000.0,
    }
}

/// « With the music »: the lowest brightness (a share of the full one), and how fast the light falls
/// back after a loud moment (ms to fall all the way), by speed.
fn beat_shape(speed: &str) -> (f64, f64) {
    match speed {
        "slow" => (0.3, 700.0),
        "fast" => (0.03, 160.0),
        _ => (0.12, 350.0),
    }
}

/// How loud the song is at `ms`, 0 to 1, against the seconds around it (a quiet song pulses as
/// much as a loud one): the profile has ten values a second, read between two of them.
pub fn loudness_at(profile: &[u8], ms: i64) -> Option<f64> {
    if ms < 0 || profile.is_empty() {
        return None;
    }
    let at = ms as f64 / 100.0;
    let i = at.floor() as usize;
    let a = *profile.get(i)? as f64;
    let b = profile.get(i + 1).map_or(a, |v| *v as f64);
    let v = a + (b - a) * (at - i as f64);
    // Two seconds before and after.
    let around = &profile[i.saturating_sub(20)..(i + 21).min(profile.len())];
    let lo = *around.iter().min()? as f64;
    let hi = *around.iter().max()? as f64;
    Some(if hi - lo < 12.0 { v / 255.0 } else { ((v - lo) / (hi - lo)).clamp(0.0, 1.0) })
}

/// What an area streams: its link, its beat, what it shows, and where its lights are.
pub struct Live {
    pub area: String,
    pub lights: Vec<u16>,
    pub dtls: u32,
    pub ticks: u32,
    pub show: Show,
    profile: Option<Vec<u8>>,
    asked_at: i64,
    seq: u8,
    /// « With the music »: the brightness of the last frame, from which the light falls back.
    level: f64,
    last_ms: i64,
    /// « With the music »: the hits heard so far (each moves the colours on), the time of the last,
    /// and until when a loud one flashes white.
    hits: u64,
    hit_ms: i64,
    flash_until: i64,
}

/// A hit: the song gets that much louder within [`HIT_WINDOW_MS`], loud enough, at most every
/// [`HIT_GAP_MS`]; that much more, it flashes.
const HIT_RISE: f64 = 0.25;
const FLASH_RISE: f64 = 0.55;
const HIT_WINDOW_MS: i64 = 150;
const HIT_GAP_MS: i64 = 250;
const FLASH_MS: i64 = 70;

/// The colours the lamps take with the music: those asked, else the colour, its opposite, and the
/// two between.
fn palette(s: &Show) -> Vec<[f64; 3]> {
    if s.others.is_empty() {
        vec![s.rgb, turn(s.rgb, 180.0), turn(s.rgb, 90.0), turn(s.rgb, -90.0)]
    } else {
        std::iter::once(s.rgb).chain(s.others.iter().copied()).collect()
    }
}

impl Live {
    /// Starts the stream of an area: the bridge opens it (with the key of the stream), then the
    /// DTLS link and the beat.
    pub fn start(host_: &str, key: &StreamKey, area: &str, lights: Vec<u16>, show: Show) -> Result<Live> {
        let psk = key.psk().ok_or_else(|| Error::Invalid("the key of the stream is damaged: link the bridge again".into()))?;
        put_stream(host_, key, area, true)?;
        let dtls = host::dtls(&format!("dtls://{host_}:{STREAM_PORT}"), &key.user, &psk).inspect_err(|_| {
            let _ = put_stream(host_, key, area, false);
        })?;
        let ticks = host::ticks(FRAME_MS).inspect_err(|_| host::unsubscribe(dtls))?;
        Ok(Live { area: area.into(), lights, dtls, ticks, show, profile: None, asked_at: 0, seq: 0, level: 0.0, last_ms: 0, hits: 0, hit_ms: 0, flash_until: 0 })
    }

    pub fn stop(self, host_: &str, key: Option<&StreamKey>) {
        host::unsubscribe(self.ticks);
        host::unsubscribe(self.dtls);
        if let Some(key) = key {
            let _ = put_stream(host_, key, &self.area, false);
        }
    }

    /// The time of the last frame (ms), 0 before the first.
    pub fn clock_ms(&self) -> i64 {
        self.last_ms
    }

    /// Another show on the same area: the profile is kept for the same song.
    pub fn change(&mut self, show: Show) {
        if show.url != self.show.url {
            self.profile = None;
            self.asked_at = 0;
        }
        self.show = show;
    }

    /// The factor of the brightness and the colour of the frame at `now_ms`.
    pub fn look(&mut self, now_ms: i64) -> (f64, [f64; 3]) {
        let s = &self.show;
        let p = period_ms(&s.speed);
        let phase = (now_ms as f64 / p) * std::f64::consts::TAU;
        let breathe = 0.25 + 0.75 * (0.5 + 0.5 * phase.cos());
        let look = match s.effect.as_str() {
            "fixed" => (1.0, s.rgb),
            "cycle" => (1.0, turn(s.rgb, 25.0 * phase.sin())),
            "beat" => match (self.beat(now_ms), &self.show) {
                (Some(level), s) => (level, s.rgb),
                (None, s) => (breathe, s.rgb),
            },
            _ => (breathe, s.rgb),
        };
        self.last_ms = now_ms;
        look
    }

    /// « With the music »: the brightness follows how loud the song is where it plays, rising at
    /// once and falling back at the pace of the speed; a sudden rise is a hit. None without the
    /// song's profile (yet).
    fn beat(&mut self, now_ms: i64) -> Option<f64> {
        let url = self.show.url.clone()?;
        if self.profile.is_none() && now_ms - self.asked_at >= 1000 {
            self.asked_at = now_ms;
            self.profile = host::media_profile(&url);
        }
        let song = self.show.song_ms(now_ms);
        let profile = self.profile.as_deref()?;
        let loud = loudness_at(profile, song)?;
        let rise = loud - loudness_at(profile, song - HIT_WINDOW_MS).unwrap_or(loud);
        if rise >= HIT_RISE && loud >= 0.5 && now_ms - self.hit_ms >= HIT_GAP_MS {
            self.hits += 1;
            self.hit_ms = now_ms;
            if rise >= FLASH_RISE {
                self.flash_until = now_ms + FLASH_MS;
            }
        }
        let (floor, fall_ms) = beat_shape(&self.show.speed);
        let dt = if self.last_ms > 0 { (now_ms - self.last_ms).clamp(0, 500) as f64 } else { 0.0 };
        let target = loud.powf(1.4);
        self.level = if target >= self.level { target } else { (self.level - dt / fall_ms).max(target) };
        Some(floor + (1.0 - floor) * self.level)
    }

    /// What each lamp shows at `now_ms`: its brightness factor and its colour. With the music, slow,
    /// they all pulse in the colour; medium, they take the colours of its palette, which move on
    /// every four hits; fast, every hit, the lamps take turns and a loud hit flashes white.
    pub fn lamps(&mut self, now_ms: i64) -> Vec<(f64, [f64; 3])> {
        let n = self.lights.len();
        // Several colours asked: each lamp takes one, the effect on top; with the music, they move.
        let mixed = |look: (f64, [f64; 3]), s: &Show| -> Vec<(f64, [f64; 3])> {
            if s.others.is_empty() {
                return vec![look; n];
            }
            let pal = palette(s);
            (0..n).map(|i| if i % pal.len() == 0 { look } else { (look.0, pal[i % pal.len()]) }).collect()
        };
        if self.show.effect != "beat" || self.show.speed == "slow" {
            let look = self.look(now_ms);
            return mixed(look, &self.show);
        }
        let Some(level) = self.beat(now_ms) else {
            let look = self.look(now_ms);
            return mixed(look, &self.show);
        };
        self.last_ms = now_ms;
        let pal = palette(&self.show);
        let fast = self.show.speed == "fast";
        let step = if fast { self.hits } else { self.hits / 4 } as usize;
        if fast && now_ms < self.flash_until {
            return vec![(1.0 / self.show.brightness.max(0.01), [1.0, 1.0, 1.0]); n];
        }
        (0..n)
            .map(|i| {
                let rgb = pal[(i + step) % pal.len()];
                let dimmed = fast && n > 1 && (i + step) % 2 == 1;
                (if dimmed { level * 0.2 } else { level }, rgb)
            })
            .collect()
    }

    /// The frame at `now_ms` (HueStream, version 1: each light by its number, in 16-bit RGB).
    pub fn frame(&mut self, now_ms: i64) -> Vec<u8> {
        let lamps = self.lamps(now_ms);
        let brightness = self.show.brightness;
        let scale = |c: f64, factor: f64| ((c * factor * brightness).clamp(0.0, 1.0) * 65535.0).round() as u16;
        let mut m = Vec::with_capacity(16 + 9 * self.lights.len());
        m.extend_from_slice(b"HueStream");
        m.extend_from_slice(&[0x01, 0x00, self.seq, 0x00, 0x00, 0x00, 0x00]);
        self.seq = self.seq.wrapping_add(1);
        for (id, (factor, rgb)) in self.lights.iter().zip(lamps) {
            m.push(0x00);
            m.extend_from_slice(&id.to_be_bytes());
            for c in rgb {
                m.extend_from_slice(&scale(c, factor).to_be_bytes());
            }
        }
        m
    }
}

/// Opens or closes the stream of an area on the bridge (with the key of the stream: the bridge
/// takes the frames of the app that opened it).
fn put_stream(host_: &str, key: &StreamKey, area: &str, active: bool) -> Result<()> {
    let body = json!({"stream": {"active": active}}).to_string();
    let a = host::request("PUT", &format!("http://{host_}/api/{}/groups/{area}", key.user), &[("Content-Type", "application/json")], Some(body.as_bytes()), 5000)?;
    match answer_json(&a)?.as_array().and_then(|a| a.iter().find_map(|r| r.get("error").cloned())) {
        Some(e) => Err(Error::Invalid(e["description"].as_str().unwrap_or("the bridge refuses the stream").to_string())),
        None => Ok(()),
    }
}

/// The entertainment areas of the bridge (`/groups` of type "Entertainment"): their number, name and
/// lights (by number).
pub fn areas_of(groups: &Value) -> Vec<(String, String, Vec<u16>)> {
    let mut out: Vec<(String, String, Vec<u16>)> = groups
        .as_object()
        .map(|o| {
            o.iter()
                .filter(|(_, g)| g["type"] == "Entertainment")
                .map(|(id, g)| {
                    let lights = g["lights"].as_array().map(|l| l.iter().filter_map(|x| x.as_str()?.parse().ok()).collect()).unwrap_or_default();
                    (id.clone(), g["name"].as_str().unwrap_or("Zone").to_string(), lights)
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by_key(|(id, _, _)| id.parse::<u64>().unwrap_or(0));
    out
}
