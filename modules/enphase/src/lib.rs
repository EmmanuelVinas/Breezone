//! Enphase IQ Gateway (Envoy), on the local network, as pyenphase reads it.
//!
//! `/info` (XML, open) gives the serial number and the firmware. From firmware 7 the gateway
//! answers in HTTPS (its own certificate) and wants a token: the Enlighten account gives one, once
//! (`login/login.json` then `entrez…/tokens`, valid a year for an owner), kept in the source's
//! store; a token can also be pasted (accounts with two-factor authentication). Older firmware
//! answers in HTTP without one.
//!
//! Devices: the production (`/production.json`, the production CT when there is one, the
//! micro-inverters otherwise), each micro-inverter (`/api/v1/production/inverters`), the grid
//! (net-consumption CT, with its energy from `/ivp/meters/readings`), the consumption (total
//! consumption CT), the IQ Batteries (`/ivp/ensemble/inventory` and `/ivp/ensemble/power`, or the
//! older AC Batteries of `/production.json`) and their backup reserve (`/admin/lib/tariff`).

use breezone_module_sdk::{device, host, json, module, Described, DeviceInfo, Driver, Error, Found, Result, State, Value};
use std::cell::RefCell;

const LOGIN_URL: &str = "https://enlighten.enphaseenergy.com/login/login.json";
const TOKEN_URL: &str = "https://entrez.enphaseenergy.com/tokens";
const TIMEOUT_MS: u32 = 10_000;
/// Watts under which a battery counts as idle.
const IDLE_W: f64 = 10.0;

fn round(v: f64, digits: i32) -> f64 {
    let f = 10f64.powi(digits);
    (v * f).round() / f
}

fn kwh(wh: Option<f64>) -> Option<f64> {
    wh.map(|w| round(w / 1000.0, 3))
}

/// The text of the first `<tag>` of an XML document (enough for `/info`).
fn xml_tag<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let start = xml.find(&format!("<{tag}>"))? + tag.len() + 2;
    let end = xml[start..].find(&format!("</{tag}>"))? + start;
    Some(xml[start..end].trim())
}

fn form_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// What `/info` says of a gateway.
#[derive(Debug, Clone, PartialEq)]
pub struct Info {
    pub serial: String,
    /// "D7.6.185".
    pub firmware: Option<String>,
    /// Firmware 7 and later: HTTPS and a token.
    pub needs_token: bool,
    /// `https://host` or `http://host`.
    base: String,
}

fn parse_info(xml: &str, base: String) -> Option<Info> {
    if !xml.contains("<envoy_info>") {
        return None;
    }
    let serial = xml_tag(xml, "sn").filter(|s| !s.is_empty())?.to_string();
    let firmware = xml_tag(xml, "software").map(str::to_string);
    let major = firmware.as_deref().and_then(|f| f.trim_start_matches(|c: char| !c.is_ascii_digit()).split('.').next()?.parse::<u32>().ok()).unwrap_or(0);
    let needs_token = major >= 7 || xml.contains("<web-tokens>true</web-tokens>");
    Some(Info { serial, firmware, needs_token, base })
}

/// `/info`, in HTTPS first (firmware 7 and later), then in HTTP.
fn read_info(host_: &str, timeout_ms: u32) -> Option<Info> {
    ["https", "http"].into_iter().find_map(|scheme| {
        let base = format!("{scheme}://{host_}");
        let answer = host::request_insecure("GET", &format!("{base}/info"), &[], None, timeout_ms).ok().filter(|a| a.status == 200)?;
        parse_info(&String::from_utf8_lossy(&answer.body), base)
    })
}

/// Host or `host:port` on the local network.
fn valid_host(host: &str) -> bool {
    !host.is_empty() && host.len() <= 253 && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'))
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64()
}

/// The `production.json` entry of a kind (`eim` meters by their measurement).
fn entry<'a>(production: &'a Value, list: &str, kind: &str, measurement: Option<&str>) -> Option<&'a Value> {
    production[list].as_array()?.iter().find(|e| e["type"] == kind && measurement.is_none_or(|m| e["measurementType"] == m))
}

/// A meter of `production.json` that measures (its CT is fitted and enabled).
fn active<'a>(production: &'a Value, list: &str, measurement: &str) -> Option<&'a Value> {
    entry(production, list, "eim", Some(measurement)).filter(|e| e["activeCount"].as_u64().unwrap_or(0) > 0)
}

/// What the gateway has, as read at the last describe.
#[derive(Debug, Clone, Default, PartialEq)]
struct Layout {
    inverters: Vec<String>,
    grid: bool,
    grid_energy: bool,
    consumption: bool,
    /// IQ Batteries (Encharge) by serial number.
    batteries: Vec<String>,
    /// Older AC Batteries, as one.
    acb: bool,
    reserve: bool,
}

pub struct Enphase {
    host: String,
    email: Option<String>,
    password: Option<String>,
    /// A token pasted in the source, used before the account's.
    pasted: Option<String>,
    info: RefCell<Option<Info>>,
    /// What the gateway has, found on describe (it changes only when an installer adds a part).
    layout: RefCell<Option<Layout>>,
}

impl Enphase {
    fn known_layout(&self, production: &Value) -> Layout {
        if let Some(l) = self.layout.borrow().clone() {
            return l;
        }
        let l = self.layout(production);
        *self.layout.borrow_mut() = Some(l.clone());
        l
    }

    fn info(&self) -> Result<Info> {
        if let Some(info) = self.info.borrow().clone() {
            return Ok(info);
        }
        let info = read_info(&self.host, TIMEOUT_MS).ok_or_else(|| Error::Unreachable(format!("no Enphase gateway answers at {}", self.host)))?;
        *self.info.borrow_mut() = Some(info.clone());
        Ok(info)
    }

    fn token_key(serial: &str) -> String {
        format!("token:{serial}")
    }

    /// A token from the Enlighten account, for the gateway `serial`.
    fn login(&self, serial: &str) -> Result<String> {
        let (Some(email), Some(password)) = (self.email.as_deref(), self.password.as_deref()) else {
            return Err(Error::Invalid("this gateway wants a token: give the e-mail and password of the Enlighten account, or paste a token".into()));
        };
        let form = format!("user[email]={}&user[password]={}", form_encode(email), form_encode(password));
        let answer = host::request("POST", LOGIN_URL, &[("Content-Type", "application/x-www-form-urlencoded")], Some(form.as_bytes()), TIMEOUT_MS)?;
        if answer.status != 200 {
            return Err(Error::Invalid(format!("Enlighten refuses the e-mail or the password ({})", answer.status)));
        }
        let session = answer.json()?["session_id"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| Error::Invalid("Enlighten gives no session: turn off two-factor authentication, or paste a token".into()))?;
        let body = json!({"session_id": session, "serial_num": serial, "username": email}).to_string();
        let answer = host::request("POST", TOKEN_URL, &[("Content-Type", "application/json")], Some(body.as_bytes()), TIMEOUT_MS)?;
        let token = String::from_utf8_lossy(&answer.body).trim().to_string();
        if answer.status != 200 || token.split('.').count() != 3 {
            return Err(Error::Invalid(format!("Enlighten gives no token for the gateway {serial} ({}): is it on this account?", answer.status)));
        }
        host::store_set(&Self::token_key(serial), Some(token.as_bytes()));
        Ok(token)
    }

    fn token(&self, info: &Info) -> Result<String> {
        if let Some(t) = &self.pasted {
            return Ok(t.clone());
        }
        if let Some(t) = host::store_get(&Self::token_key(&info.serial)).and_then(|b| String::from_utf8(b).ok()) {
            return Ok(t);
        }
        self.login(&info.serial)
    }

    /// A request to the gateway, with its token when it wants one (asked again once if refused).
    fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<host::Answer> {
        let info = self.info()?;
        let url = format!("{}{path}", info.base);
        let body = body.map(|b| b.to_string());
        let send = |token: Option<&str>| {
            let bearer = token.map(|t| format!("Bearer {t}"));
            let mut headers: Vec<(&str, &str)> = vec![];
            if let Some(b) = &bearer {
                headers.push(("Authorization", b));
            }
            if body.is_some() {
                headers.push(("Content-Type", "application/json"));
            }
            host::request_insecure(method, &url, &headers, body.as_deref().map(str::as_bytes), TIMEOUT_MS)
        };
        if !info.needs_token {
            return send(None);
        }
        let answer = send(Some(&self.token(&info)?))?;
        if answer.status != 401 && answer.status != 403 {
            return Ok(answer);
        }
        if self.pasted.is_some() {
            return Err(Error::Invalid("the gateway refuses the pasted token: paste a new one".into()));
        }
        host::store_set(&Self::token_key(&info.serial), None);
        send(Some(&self.login(&info.serial)?))
    }

    fn get(&self, path: &str) -> Result<Value> {
        let answer = self.call("GET", path, None)?;
        if answer.status != 200 {
            return Err(Error::Unreachable(format!("{path}: {}", answer.status)));
        }
        answer.json()
    }

    /// What the gateway answers on a path it may not have (older firmware, no battery…).
    fn optional(&self, path: &str) -> Option<Value> {
        self.get(path).ok()
    }

    fn production(&self) -> Result<Value> {
        self.get("/production.json?details=1")
    }

    fn inverters(&self) -> Vec<Value> {
        self.optional("/api/v1/production/inverters").and_then(|v| v.as_array().cloned()).unwrap_or_default()
    }

    /// The eid of the enabled meter of a measurement (`net-consumption`…).
    fn meter(meters: &Value, measurement: &str) -> Option<u64> {
        meters.as_array()?.iter().find(|m| m["measurementType"] == measurement && m["state"] == "enabled")?["eid"].as_u64()
    }

    fn encharges(&self) -> Vec<Value> {
        self.optional("/ivp/ensemble/inventory")
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .into_iter()
            .filter(|g| g["type"] == "ENCHARGE")
            .flat_map(|g| g["devices"].as_array().cloned().unwrap_or_default())
            .collect()
    }

    fn layout(&self, production: &Value) -> Layout {
        let inverters = self.inverters().iter().filter_map(|i| i["serialNumber"].as_str().map(str::to_string)).collect();
        let meters = self.optional("/ivp/meters");
        let grid_meter = meters.as_ref().and_then(|m| Self::meter(m, "net-consumption"));
        let batteries: Vec<String> = self.encharges().iter().filter_map(|d| d["serial_num"].as_str().map(str::to_string)).collect();
        let acb = batteries.is_empty() && entry(production, "storage", "acb", None).is_some_and(|e| e["activeCount"].as_u64().unwrap_or(0) > 0);
        let reserve = (!batteries.is_empty() || acb) && self.optional("/admin/lib/tariff").is_some_and(|t| !t["tariff"]["storage_settings"]["reserved_soc"].is_null());
        Layout {
            inverters,
            grid: grid_meter.is_some() || active(production, "consumption", "net-consumption").is_some(),
            grid_energy: grid_meter.is_some(),
            consumption: active(production, "consumption", "total-consumption").is_some(),
            batteries,
            acb,
            reserve,
        }
    }

    fn devices(&self, l: &Layout, info: &Info) -> Vec<DeviceInfo> {
        let short = &info.serial[info.serial.len().saturating_sub(4)..];
        let mut out = vec![device("production", "solar.inverter", &["energy.power@1", "solar.inverter@1"], format!("Enphase production ({short})"))];
        for inv in &l.inverters {
            out.push(device(format!("inv:{inv}"), "solar.panel", &["energy.power@1"], format!("Micro-onduleur {}", &inv[inv.len().saturating_sub(4)..])));
        }
        if l.grid {
            let traits: &[&str] = if l.grid_energy { &["energy.power@1", "energy.meter@1"] } else { &["energy.power@1"] };
            out.push(device("grid", "energy.meter", traits, "Enphase réseau"));
        }
        if l.consumption {
            out.push(device("consumption", "energy.power", &["energy.power@1"], "Enphase consommation"));
        }
        if !l.batteries.is_empty() || l.acb {
            out.push(device("battery", "energy.battery", &["energy.battery@1", "energy.power@1"], "Enphase batterie"));
        }
        if l.reserve {
            out.push(device("battery/reserve", "generic.number", &["generic.number@1"], "Réserve de secours"));
        }
        out
    }

    fn states(&self, l: &Layout, production: &Value) -> Vec<(String, State)> {
        let mut out = vec![];
        let inverters = self.inverters();

        let mut s = State::new();
        let eim = active(production, "production", "production");
        let micro = entry(production, "production", "inverters", None);
        let power = eim.or(micro).and_then(|e| num(&e["wNow"])).unwrap_or(0.0).max(0.0);
        s.insert("power".into(), json!(round(power, 1)));
        let today = eim.and_then(|e| num(&e["whToday"])).or_else(|| self.optional("/api/v1/production").and_then(|p| num(&p["wattHoursToday"])));
        s.insert("energy_today".into(), json!(kwh(today).unwrap_or(0.0)));
        if let Some(total) = kwh(eim.or(micro).and_then(|e| num(&e["whLifetime"]))) {
            s.insert("energy_total".into(), json!(total));
        }
        s.insert("panels".into(), json!(inverters.len()));
        out.push(("production".to_string(), s));

        for i in &inverters {
            let Some(serial) = i["serialNumber"].as_str() else { continue };
            let mut s = State::new();
            s.insert("power".into(), json!(num(&i["lastReportWatts"]).unwrap_or(0.0).max(0.0)));
            out.push((format!("inv:{serial}"), s));
        }

        if l.grid {
            let mut s = State::new();
            let readings = if l.grid_energy { self.optional("/ivp/meters/readings").zip(self.optional("/ivp/meters")) } else { None };
            let reading = readings.as_ref().and_then(|(r, m)| {
                let eid = Self::meter(m, "net-consumption")?;
                r.as_array()?.iter().find(|x| x["eid"].as_u64() == Some(eid)).cloned()
            });
            let power = reading.as_ref().and_then(|r| num(&r["activePower"])).or_else(|| active(production, "consumption", "net-consumption").and_then(|e| num(&e["wNow"])));
            s.insert("power".into(), json!(round(power.unwrap_or(0.0), 1)));
            if let Some(r) = &reading {
                if let Some(v) = num(&r["voltage"]) {
                    s.insert("voltage".into(), json!(round(v, 1)));
                }
                s.insert("energy_in".into(), json!(kwh(num(&r["actEnergyDlvd"])).unwrap_or(0.0)));
                if let Some(e) = kwh(num(&r["actEnergyRcvd"])) {
                    s.insert("energy_out".into(), json!(e));
                }
            }
            out.push(("grid".to_string(), s));
        }

        if l.consumption {
            let mut s = State::new();
            let w = active(production, "consumption", "total-consumption").and_then(|e| num(&e["wNow"])).unwrap_or(0.0);
            s.insert("power".into(), json!(round(w.max(0.0), 1)));
            out.push(("consumption".to_string(), s));
        }

        if !l.batteries.is_empty() || l.acb {
            out.push(("battery".to_string(), self.battery(l, production)));
        }

        if l.reserve {
            if let Some(reserve) = self.optional("/admin/lib/tariff").and_then(|t| num(&t["tariff"]["storage_settings"]["reserved_soc"])) {
                let mut s = State::new();
                s.insert("value".into(), json!(reserve.round()));
                s.insert("min".into(), json!(0));
                s.insert("max".into(), json!(100));
                s.insert("step".into(), json!(1));
                s.insert("unit".into(), json!("%"));
                out.push(("battery/reserve".to_string(), s));
            }
        }
        out
    }

    fn battery(&self, l: &Layout, production: &Value) -> State {
        // Enphase counts the power of a battery positive when it gives; Breezone when it charges.
        let (soc, capacity, given) = if l.batteries.is_empty() {
            let acb = entry(production, "storage", "acb", None).cloned().unwrap_or_default();
            (num(&acb["percentFull"]).unwrap_or(0.0), None, num(&acb["wNow"]).unwrap_or(0.0))
        } else {
            let devices = self.encharges();
            let wh: f64 = devices.iter().filter_map(|d| num(&d["encharge_capacity"])).sum();
            let soc = if wh > 0.0 {
                devices.iter().filter_map(|d| Some(num(&d["percentFull"])? * num(&d["encharge_capacity"])?)).sum::<f64>() / wh
            } else {
                let socs: Vec<f64> = devices.iter().filter_map(|d| num(&d["percentFull"])).collect();
                socs.iter().sum::<f64>() / socs.len().max(1) as f64
            };
            let power = self.optional("/ivp/ensemble/power");
            // The gateway names this list "devices:", colon included.
            let list = power.as_ref().and_then(|p| p.get("devices:").or_else(|| p.get("devices"))).and_then(Value::as_array).cloned().unwrap_or_default();
            let mw: f64 = list.iter().filter_map(|d| num(&d["real_power_mw"])).sum();
            (soc, (wh > 0.0).then(|| round(wh / 1000.0, 2)), mw / 1000.0)
        };
        let mut s = State::new();
        s.insert("soc".into(), json!(soc.round().clamp(0.0, 100.0) as i64));
        let status = if given > IDLE_W {
            "discharging"
        } else if given < -IDLE_W {
            "charging"
        } else {
            "idle"
        };
        s.insert("status".into(), json!(status));
        if let Some(c) = capacity {
            s.insert("capacity".into(), json!(c));
        }
        s.insert("output_power".into(), json!(round(given.max(0.0), 1)));
        s.insert("power".into(), json!(round(-given, 1)));
        s
    }

    fn set_reserve(&self, value: f64) -> Result<()> {
        if !(0.0..=100.0).contains(&value) {
            return Err(Error::Invalid(format!("reserve out of 0–100 %: {value}")));
        }
        let mut tariff = self.get("/admin/lib/tariff")?;
        let settings = tariff["tariff"]["storage_settings"].as_object_mut().ok_or_else(|| Error::Unsupported("no battery settings on this gateway".into()))?;
        settings.insert("reserved_soc".into(), json!(value.round()));
        let answer = self.call("PUT", "/admin/lib/tariff", Some(&json!({"tariff": tariff["tariff"]})))?;
        if answer.status / 100 != 2 {
            return Err(Error::Unreachable(format!("the gateway refuses the reserve ({})", answer.status)));
        }
        Ok(())
    }
}

impl Driver for Enphase {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let text = |v: Option<&Value>, k: &str| v.and_then(|v| v[k].as_str()).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let host_ = text(Some(&config), "host").unwrap_or_default();
        if !valid_host(&host_) {
            return Err(Error::Invalid("invalid gateway address".into()));
        }
        Ok(Enphase {
            host: host_,
            email: text(Some(&config), "email"),
            password: text(secret.as_ref(), "password"),
            pasted: text(secret.as_ref(), "token"),
            info: RefCell::default(),
            layout: RefCell::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        let info = self.info()?;
        let production = self.production()?;
        let layout = self.layout(&production);
        *self.layout.borrow_mut() = Some(layout.clone());
        Ok(Described { model: "Enphase IQ Gateway".into(), firmware: info.firmware.clone(), devices: self.devices(&layout, &info), identity: Some(info.serial) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let production = self.production()?;
        Ok(self.states(&self.known_layout(&production), &production))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        match (reference, trait_name, action) {
            ("battery/reserve", "generic.number", "set") => {
                let value = params.get("value").and_then(Value::as_f64).ok_or_else(|| Error::Invalid("value expected".into()))?;
                self.set_reserve(value)
            }
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    fn diagnostic(&self) -> Result<Value> {
        let info = self.info()?;
        let production = self.production()?;
        let l = self.layout(&production);
        Ok(json!({
            "firmware": info.firmware,
            "token": info.needs_token,
            "inverters": l.inverters.len(),
            "grid": l.grid,
            "grid_energy": l.grid_energy,
            "consumption": l.consumption,
            "batteries": l.batteries.len(),
            "acb": l.acb,
            "reserve": l.reserve,
        }))
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let info = read_info(host_, 2000)?;
        Some(Found { model: "Enphase IQ Gateway".into(), device_id: Some(info.serial), firmware: info.firmware, ..Found::default() })
    }

    fn probe(host_: &str) -> Option<String> {
        read_info(host_, 2000).map(|_| "Enphase IQ Gateway".into())
    }
}

module!(Enphase);

#[cfg(test)]
mod tests;
