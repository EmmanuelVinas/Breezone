//! Electricity Maps: how carbon-intensive the electricity of the grid is now, in the zone of the
//! home (a country, or a part of one), and its share of low-carbon and renewable power. Three
//! measures (`generic.sensor@1`), which the automations read like any other: run the dishwasher
//! when the grid is clean. The user's own API key (free for personal use, one zone).
//!
//!   GET {api}/v3/carbon-intensity/latest?zone=FR | ?lat&lon   (header `auth-token`)
//!     → {zone, carbonIntensity (gCO₂eq/kWh), datetime, updatedAt, isEstimated, …}
//!   GET {api}/v3/power-breakdown/latest?…
//!     → {zone, fossilFreePercentage, renewablePercentage, …}
//!   errors → {error, message} or {status: "error", code, message}: 401 a wrong key, 403 a zone
//!     or a figure the key does not give, 404 an unknown zone, 429 too many requests.
//!
//! The figures change once an hour: they are asked every 15 minutes, kept in the store of the
//! source (a restart does not ask again), and after a refusal not asked again before the time the
//! service says. A key that does not give the breakdown keeps the intensity alone.

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Map, Result, State, Value};
use std::cell::RefCell;

pub const INTENSITY: &str = "carbon_intensity";
pub const FOSSIL_FREE: &str = "fossil_free";
pub const RENEWABLE: &str = "renewable";

/// Seconds between two readings asked.
const ASK_EVERY: i64 = 900;
/// After a refusal without a time to come back.
const WAIT_LIMITED: i64 = 3600;
/// After a failure (no network, the service down).
const WAIT_FAILED: i64 = 600;
/// A breakdown the key does not give is asked again once a day (a plan may change).
const WAIT_UNLICENSED: i64 = 86_400;
/// Older than this, the figures kept are no longer the grid's now.
const STALE: i64 = 3 * 3600;

/// What was read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Figures {
    pub zone: String,
    /// gCO₂eq/kWh; none when the service has no value.
    pub intensity: Option<f64>,
    pub fossil_free: Option<f64>,
    pub renewable: Option<f64>,
    pub estimated: bool,
    /// When the figures are for, as the service says (RFC 3339).
    pub at: Option<String>,
}

impl Figures {
    fn to_value(&self) -> Value {
        json!({"zone": self.zone, "intensity": self.intensity, "fossil_free": self.fossil_free, "renewable": self.renewable, "estimated": self.estimated, "at": self.at})
    }

    fn from_value(v: &Value) -> Self {
        Self {
            zone: v["zone"].as_str().unwrap_or_default().to_string(),
            intensity: v["intensity"].as_f64(),
            fossil_free: v["fossil_free"].as_f64(),
            renewable: v["renewable"].as_f64(),
            estimated: v["estimated"].as_bool().unwrap_or(false),
            at: v["at"].as_str().map(str::to_string),
        }
    }
}

/// Where the figures are for: a zone, else a place.
#[derive(Debug, Clone, PartialEq)]
pub enum Place {
    Zone(String),
    At(f64, f64),
}

impl Place {
    fn query(&self) -> String {
        match self {
            Place::Zone(z) => format!("zone={z}"),
            Place::At(lat, lon) => format!("lat={lat}&lon={lon}"),
        }
    }
}

/// What a refusal of the service means.
pub fn refused(status: u16, body: &[u8]) -> Error {
    let v: Value = breezone_module_sdk::serde_json::from_slice(body).unwrap_or(Value::Null);
    let code = v["code"].as_str().unwrap_or_default();
    let detail = ["message", "error"]
        .iter()
        .find_map(|k| v[*k].as_str().filter(|s| !s.is_empty()))
        .map(str::to_string)
        .unwrap_or_else(|| String::from_utf8_lossy(body).chars().take(160).collect());
    match (status, code) {
        (_, "api_key_missing" | "api_key_not_found" | "api_key_revoked") | (401, _) => Error::Invalid(format!("Electricity Maps refuses the API key ({detail})")),
        (_, "zone_not_found" | "invalid_location" | "location_not_covered") | (404, _) => Error::Invalid(format!("Electricity Maps does not know this zone ({detail})")),
        (_, "not_licensed") | (403, _) => Error::Invalid(format!("the API key does not give this zone ({detail})")),
        _ => Error::Unreachable(format!("Electricity Maps answers {status}: {detail}")),
    }
}

/// When a refusal says to come back: `Retry-After` (seconds), else in an hour.
fn retry_at(answer: &host::Answer, now: i64) -> i64 {
    answer
        .headers
        .iter()
        .find(|h| h.name.eq_ignore_ascii_case("retry-after"))
        .and_then(|h| h.value.trim().parse::<i64>().ok())
        .map(|s| now + s.clamp(60, 6 * 3600))
        .unwrap_or(now + WAIT_LIMITED)
}

pub struct ElectricityMaps {
    base: String,
    key: String,
    place: Place,
    /// The last figures, and when they were asked (unix time).
    last: RefCell<Option<(i64, Figures)>>,
}

impl ElectricityMaps {
    fn get(&self, path: &str) -> std::result::Result<Value, (Error, Option<i64>)> {
        let now = host::now();
        let url = format!("{}/v3/{path}?{}", self.base, self.place.query());
        let answer = host::request("GET", &url, &[("auth-token", &self.key), ("Accept", "application/json")], None, 20_000).map_err(|e| (e, Some(now + WAIT_FAILED)))?;
        match answer.status {
            200..=299 => answer.json().map_err(|e| (e, Some(now + WAIT_FAILED))),
            429 => Err((Error::Unreachable("Electricity Maps: too many requests".into()), Some(retry_at(&answer, now)))),
            s if s >= 500 => Err((refused(s, &answer.body), Some(now + WAIT_FAILED))),
            s => Err((refused(s, &answer.body), None)),
        }
    }

    /// The last figures: in memory, else in the store of the source.
    fn last(&self) -> Option<(i64, Figures)> {
        if let Some(l) = self.last.borrow().clone() {
            return Some(l);
        }
        let kept: Value = breezone_module_sdk::serde_json::from_slice(&host::store_get("figures")?).ok()?;
        let l = (kept["asked"].as_i64()?, Figures::from_value(&kept["figures"]));
        *self.last.borrow_mut() = Some(l.clone());
        Some(l)
    }

    fn stored_i64(key: &str) -> i64 {
        host::store_get(key).and_then(|b| String::from_utf8(b).ok()).and_then(|s| s.parse().ok()).unwrap_or(0)
    }

    /// The figures, asked again when they are old; after a refusal or a failure, not before the
    /// time it says: the last figures hold meanwhile, for a few hours.
    pub fn figures(&self) -> Result<Figures> {
        let now = host::now();
        let last = self.last();
        if let Some((_, f)) = last.as_ref().filter(|(at, _)| now - at < ASK_EVERY) {
            return Ok(f.clone());
        }
        let not_before = Self::stored_i64("retry_at");
        let asked = if now < not_before { Err(Error::Unreachable("Electricity Maps: asked again later".into())) } else { self.ask(now) };
        match asked {
            Ok(f) => {
                *self.last.borrow_mut() = Some((now, f.clone()));
                host::store_set("figures", Some(json!({"asked": now, "figures": f.to_value()}).to_string().as_bytes()));
                host::store_set("retry_at", None);
                Ok(f)
            }
            Err(e) => match last {
                // A wrong key or zone is told at once, whatever was read before.
                Some((at, f)) if !matches!(e, Error::Invalid(_)) && now - at < STALE => {
                    host::log("debug", &format!("{e:?}: the last figures are kept"));
                    Ok(f)
                }
                _ => Err(e),
            },
        }
    }

    /// One reading: the intensity, then the breakdown unless the key does not give it.
    fn ask(&self, now: i64) -> Result<Figures> {
        let wait = |until: Option<i64>| {
            if let Some(t) = until {
                host::store_set("retry_at", Some(t.to_string().as_bytes()));
            }
        };
        let body = self.get("carbon-intensity/latest").map_err(|(e, until)| {
            wait(until);
            e
        })?;
        let mut f = Figures {
            zone: body["zone"].as_str().unwrap_or_default().to_string(),
            intensity: body["carbonIntensity"].as_f64(),
            estimated: body["isEstimated"].as_bool().unwrap_or(false),
            at: body["datetime"].as_str().map(str::to_string),
            ..Figures::default()
        };
        if now >= Self::stored_i64("breakdown_after") {
            match self.get("power-breakdown/latest") {
                Ok(b) => {
                    f.fossil_free = b["fossilFreePercentage"].as_f64();
                    f.renewable = b["renewablePercentage"].as_f64();
                }
                // Not in the plan of the key: the intensity alone, asked again tomorrow.
                Err((Error::Invalid(m), _)) => {
                    host::log("info", &format!("power breakdown: {m}"));
                    host::store_set("breakdown_after", Some((now + WAIT_UNLICENSED).to_string().as_bytes()));
                }
                Err((e, until)) => {
                    host::log("debug", &format!("power breakdown: {e:?}"));
                    wait(until);
                }
            }
        }
        Ok(f)
    }

    /// Whether the key gives the breakdown (as far as is known).
    fn breakdown(&self) -> bool {
        Self::stored_i64("breakdown_after") <= host::now()
    }
}

fn measure(value: Option<f64>, unit: &str) -> State {
    let mut s = Map::new();
    s.insert("value".into(), value.map_or(Value::Null, |v| json!((v * 10.0).round() / 10.0)));
    s.insert("unit".into(), json!(unit));
    s
}

impl Driver for ElectricityMaps {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let num = |k: &str| config[k].as_f64().or_else(|| config[k].as_str().and_then(|s| s.trim().replace(',', ".").parse().ok()));
        let key = secret
            .as_ref()
            .and_then(|s| s["api_key"].as_str())
            .or_else(|| config["api_key"].as_str())
            .map(str::trim)
            .filter(|k| !k.is_empty())
            .ok_or_else(|| Error::Invalid("the API key of Electricity Maps is required".into()))?
            .to_string();
        let zone = config["zone"].as_str().map(str::trim).filter(|z| !z.is_empty()).map(str::to_string);
        let place = match (zone, num("latitude"), num("longitude")) {
            (Some(z), _, _) => {
                if !z.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                    return Err(Error::Invalid("a zone is letters and dashes (FR, DE, US-CAL-CISO)".into()));
                }
                Place::Zone(z.to_uppercase())
            }
            (None, Some(lat), Some(lon)) => Place::At(lat, lon),
            _ => return Err(Error::Invalid("give the zone, or the place of the home".into())),
        };
        let base = config["url"].as_str().unwrap_or("https://api.electricitymaps.com").trim_end_matches('/').to_string();
        Ok(ElectricityMaps { base, key, place, last: RefCell::new(None) })
    }

    fn describe(&self) -> Result<Described> {
        let f = self.figures()?;
        let mut devices = vec![device(INTENSITY, "sensor", &["generic.sensor@1"], "Intensité carbone du réseau")];
        if self.breakdown() {
            devices.push(device(FOSSIL_FREE, "sensor", &["generic.sensor@1"], "Électricité bas carbone"));
            devices.push(device(RENEWABLE, "sensor", &["generic.sensor@1"], "Électricité renouvelable"));
        }
        let model = if f.zone.is_empty() { "Electricity Maps".to_string() } else { format!("Electricity Maps ({})", f.zone) };
        Ok(Described { model, firmware: None, devices, identity: None })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let f = self.figures()?;
        let mut out = vec![(INTENSITY.to_string(), measure(f.intensity, "gCO₂eq/kWh"))];
        if self.breakdown() {
            out.push((FOSSIL_FREE.to_string(), measure(f.fossil_free, "%")));
            out.push((RENEWABLE.to_string(), measure(f.renewable, "%")));
        }
        Ok(out)
    }

    fn act(&self, _reference: &str, _trait_name: &str, _action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported("the figures of the grid are only read".into()))
    }

    fn diagnostic(&self) -> Result<Value> {
        let place = match &self.place {
            Place::Zone(z) => json!({"zone": z}),
            Place::At(..) => json!({"zone": "from the place of the home"}),
        };
        Ok(json!({
            "place": place,
            "last": self.last().map(|(asked, f)| json!({"asked": asked, "figures": f.to_value()})),
            "breakdown": self.breakdown(),
            "retry_at": Self::stored_i64("retry_at"),
        }))
    }
}

module!(ElectricityMaps);

#[cfg(test)]
mod tests;
