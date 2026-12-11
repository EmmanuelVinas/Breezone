//! Inverters, meters and batteries that speak SunSpec over Modbus TCP (SolarEdge, Fronius,
//! SMA, Huawei with its SunSpec option, Kostal, Victron, ABB…).
//!
//! The registers start with "SunS" at 40000 (or 0, or 50000), then a chain of models, each
//! `id · length · data`, up to the id 0xFFFF. Read here:
//! * 1, common: manufacturer, model, version, serial number;
//! * 101 to 103, inverter (integers and scale factors): power, energy, frequency, temperature;
//! * 160, MPPT: power, voltage, current of each input. The inputs a battery uses (GEN24:
//!   "StCha", "StDisCha") give the power of the battery;
//! * 201 to 204, meter: power and energies, imported counted positive;
//! * 124, storage: charge, state, and the backup reserve (`MinRsvPct`), which can be set.
//!
//! Without a day counter in SunSpec, today's energy is the lifetime energy minus what it was at
//! the start of the day (in the server's time zone), or at the first read of the day.

use breezone_module_sdk::{device, host, json, module, Described, DeviceInfo, Driver, Error, Found, LengthPrefix, ReadUntil, Result, State, Value};
use std::cell::{Cell, RefCell};

pub const PORT: u16 = 502;
const BASES: [u16; 3] = [40000, 0, 50000];
const MARKER: [u16; 2] = [0x5375, 0x6e53];
const END: u16 = 0xffff;
const TIMEOUT_MS: u32 = 4000;
/// Registers a request may read at most (Modbus allows 125).
const MAX_READ: u16 = 120;
/// Watts under which a battery counts as idle.
const IDLE_W: f64 = 10.0;

// ---------------------------------------------------------------------------------------
// Modbus TCP
// ---------------------------------------------------------------------------------------

fn mbap(transaction: u16, unit: u8, pdu: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(pdu.len() + 7);
    out.extend_from_slice(&transaction.to_be_bytes());
    out.extend_from_slice(&[0, 0]);
    out.extend_from_slice(&(pdu.len() as u16 + 1).to_be_bytes());
    out.push(unit);
    out.extend_from_slice(pdu);
    out
}

/// "Read holding registers" (function 3).
pub fn read_request(transaction: u16, unit: u8, address: u16, count: u16) -> Vec<u8> {
    let mut pdu = vec![3];
    pdu.extend_from_slice(&address.to_be_bytes());
    pdu.extend_from_slice(&count.to_be_bytes());
    mbap(transaction, unit, &pdu)
}

/// "Write single register" (function 6).
pub fn write_request(transaction: u16, unit: u8, address: u16, value: u16) -> Vec<u8> {
    let mut pdu = vec![6];
    pdu.extend_from_slice(&address.to_be_bytes());
    pdu.extend_from_slice(&value.to_be_bytes());
    mbap(transaction, unit, &pdu)
}

/// The PDU of an answer, checked against the request's transaction.
fn pdu_of(answer: &[u8], transaction: u16) -> Result<&[u8]> {
    if answer.len() < 9 {
        return Err(Error::Invalid("Modbus answer too short".into()));
    }
    if u16::from_be_bytes([answer[0], answer[1]]) != transaction {
        return Err(Error::Invalid("Modbus answer to another request".into()));
    }
    let len = u16::from_be_bytes([answer[4], answer[5]]) as usize;
    let pdu = answer.get(7..6 + len).ok_or_else(|| Error::Invalid("incomplete Modbus answer".into()))?;
    if pdu[0] & 0x80 != 0 {
        let code = pdu.get(1).copied().unwrap_or(0);
        return Err(Error::Invalid(format!("Modbus exception {code} (function {})", pdu[0] & 0x7f)));
    }
    Ok(pdu)
}

fn registers_of(pdu: &[u8], count: u16) -> Result<Vec<u16>> {
    let bytes = *pdu.get(1).ok_or_else(|| Error::Invalid("empty Modbus answer".into()))? as usize;
    let data = pdu.get(2..2 + bytes).filter(|_| bytes == count as usize * 2).ok_or_else(|| Error::Invalid("Modbus answer of the wrong size".into()))?;
    Ok(data.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect())
}

/// A Modbus answer ends at the length its header announces (bytes 4 and 5), plus the 6 before.
fn until() -> ReadUntil {
    ReadUntil::LengthPrefixed(LengthPrefix { offset: 4, size: 2, big_endian: true, adds: 6 })
}

// ---------------------------------------------------------------------------------------
// SunSpec values
// ---------------------------------------------------------------------------------------

/// The registers of a model, with SunSpec's "not implemented" values read as nothing.
struct Block<'a>(&'a [u16]);

impl Block<'_> {
    fn u16(&self, i: usize) -> Option<u16> {
        self.0.get(i).copied().filter(|v| *v != 0xffff)
    }

    fn i16(&self, i: usize) -> Option<i16> {
        self.0.get(i).map(|v| *v as i16).filter(|v| *v != i16::MIN)
    }

    fn acc32(&self, i: usize) -> Option<u32> {
        let v = (u32::from(*self.0.get(i)?) << 16) | u32::from(*self.0.get(i + 1)?);
        (v != 0).then_some(v)
    }

    fn sf(&self, i: usize) -> Option<i32> {
        self.i16(i).map(i32::from).filter(|s| (-10..=10).contains(s))
    }

    fn scaled(&self, raw: Option<f64>, sf: usize) -> Option<f64> {
        let v = raw? * 10f64.powi(self.sf(sf)?);
        Some((v * 1000.0).round() / 1000.0)
    }

    fn signed(&self, i: usize, sf: usize) -> Option<f64> {
        self.scaled(self.i16(i).map(f64::from), sf)
    }

    fn unsigned(&self, i: usize, sf: usize) -> Option<f64> {
        self.scaled(self.u16(i).map(f64::from), sf)
    }

    fn energy(&self, i: usize, sf: usize) -> Option<f64> {
        self.scaled(self.acc32(i).map(f64::from), sf)
    }

    fn text(&self, i: usize, n: usize) -> Option<String> {
        let bytes: Vec<u8> = self.0.get(i..i + n)?.iter().flat_map(|r| r.to_be_bytes()).take_while(|b| *b != 0).collect();
        let s = String::from_utf8_lossy(&bytes).trim().to_string();
        (!s.is_empty()).then_some(s)
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// A model found in the chain: its id, where its data starts and how long it is.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Model {
    id: u16,
    at: u16,
    len: u16,
    unit: u8,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Common {
    manufacturer: Option<String>,
    model: Option<String>,
    version: Option<String>,
    serial: Option<String>,
}

fn common_of(b: &Block) -> Common {
    Common { manufacturer: b.text(0, 16), model: b.text(16, 16), version: b.text(40, 8), serial: b.text(48, 16) }
}

/// An input of model 160.
struct Input {
    id: u16,
    name: String,
    power: Option<f64>,
    voltage: Option<f64>,
    current: Option<f64>,
    /// Lifetime energy, kWh.
    energy: Option<f64>,
}

fn mppt_inputs(b: &Block) -> Vec<Input> {
    let n = b.u16(6).unwrap_or(0) as usize;
    (0..n.min(16))
        .filter_map(|k| {
            let at = 8 + k * 20;
            b.0.get(at + 19)?;
            let id = b.u16(at).unwrap_or(k as u16 + 1);
            let name = b.text(at + 1, 8).unwrap_or_else(|| format!("{id}"));
            let current = b.scaled(b.u16(at + 9).map(f64::from), 0);
            let voltage = b.scaled(b.u16(at + 10).map(f64::from), 1);
            let power = b.scaled(b.u16(at + 11).map(f64::from), 2);
            let energy = b.scaled(b.acc32(at + 12).map(f64::from), 3).map(|wh| wh / 1000.0);
            Some(Input { id, name, power, voltage, current, energy })
        })
        .collect()
}

/// Inputs of a battery on model 160 (GEN24: "StCha 3" charges it, "StDisCha 4" discharges it).
fn battery_input(name: &str) -> Option<bool> {
    let n = name.to_ascii_lowercase();
    if n.starts_with("stdischa") || n.contains("discharge") {
        Some(false)
    } else if n.starts_with("stcha") || n.contains("charge") {
        Some(true)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------------------
// Today's energy
// ---------------------------------------------------------------------------------------

/// Lifetime energy at the start of the day, kept in the store: "2026-12-11 12345.678".
fn today(reference: &str, tz: chrono_tz::Tz, now: i64, total: f64) -> f64 {
    let Some(day) = chrono::DateTime::from_timestamp(now, 0).map(|t| t.with_timezone(&tz).date_naive().to_string()) else { return 0.0 };
    let key = format!("day:{reference}");
    let kept = host::store_get(&key).and_then(|b| String::from_utf8(b).ok());
    let start = kept.as_deref().and_then(|k| k.split_once(' ')).filter(|(d, _)| *d == day).and_then(|(_, v)| v.parse::<f64>().ok()).filter(|v| *v <= total);
    let start = start.unwrap_or_else(|| {
        host::store_set(&key, Some(format!("{day} {total}").as_bytes()));
        total
    });
    ((total - start) * 1000.0).round() / 1000.0
}

// ---------------------------------------------------------------------------------------
// Driver
// ---------------------------------------------------------------------------------------

fn valid_host(host: &str) -> bool {
    !host.is_empty() && host.len() <= 253 && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'))
}

pub struct SunSpec {
    addr: String,
    units: Vec<u8>,
    tz: chrono_tz::Tz,
    transaction: Cell<u16>,
    models: RefCell<Option<Vec<Model>>>,
}

impl SunSpec {
    fn exchange(&self, frame: impl Fn(u16) -> Vec<u8>) -> Result<Vec<u8>> {
        let t = self.transaction.get().wrapping_add(1);
        self.transaction.set(t);
        let answer = host::exchange(&format!("tcp://{}", self.addr), &frame(t), until(), TIMEOUT_MS)?;
        Ok([t.to_be_bytes().to_vec(), answer].concat())
    }

    fn registers(&self, unit: u8, address: u16, count: u16) -> Result<Vec<u16>> {
        let mut out = Vec::with_capacity(count as usize);
        let mut at = address;
        while out.len() < count as usize {
            let n = (count - out.len() as u16).min(MAX_READ);
            let raw = self.exchange(|t| read_request(t, unit, at, n))?;
            let t = u16::from_be_bytes([raw[0], raw[1]]);
            out.extend(registers_of(pdu_of(&raw[2..], t)?, n)?);
            at = at.wrapping_add(n);
        }
        Ok(out)
    }

    fn write(&self, unit: u8, address: u16, value: u16) -> Result<()> {
        let raw = self.exchange(|t| write_request(t, unit, address, value))?;
        let t = u16::from_be_bytes([raw[0], raw[1]]);
        let pdu = pdu_of(&raw[2..], t)?;
        if pdu.get(3..5) != Some(&value.to_be_bytes()[..]) {
            return Err(Error::Invalid("the device did not take the value".into()));
        }
        Ok(())
    }

    /// The models of a unit, following the chain from "SunS".
    fn chain(&self, unit: u8) -> Result<Vec<Model>> {
        let base = BASES
            .into_iter()
            .find(|b| self.registers(unit, *b, 2).is_ok_and(|r| r == MARKER))
            .ok_or_else(|| Error::Invalid(format!("no SunSpec registers on unit {unit} (40000, 0, 50000)")))?;
        let mut out = vec![];
        let mut at = base + 2;
        for _ in 0..64 {
            let head = self.registers(unit, at, 2)?;
            if head[0] == END || head[0] == 0 {
                break;
            }
            out.push(Model { id: head[0], at: at + 2, len: head[1], unit });
            at = at.checked_add(2 + head[1]).ok_or_else(|| Error::Invalid("SunSpec chain past the registers".into()))?;
        }
        Ok(out)
    }

    fn models(&self) -> Result<Vec<Model>> {
        if let Some(m) = self.models.borrow().clone() {
            return Ok(m);
        }
        let mut all = vec![];
        for unit in &self.units {
            match self.chain(*unit) {
                Ok(m) => all.extend(m),
                // The first unit is the device; another (a meter) may be missing.
                Err(e) if *unit == self.units[0] => return Err(e),
                Err(_) => {}
            }
        }
        *self.models.borrow_mut() = Some(all.clone());
        Ok(all)
    }

    fn block(&self, m: &Model) -> Result<Vec<u16>> {
        self.registers(m.unit, m.at, m.len)
    }

    fn find(models: &[Model], ids: std::ops::RangeInclusive<u16>) -> Option<Model> {
        models.iter().find(|m| ids.contains(&m.id)).copied()
    }

    fn common(&self, models: &[Model]) -> Result<Common> {
        match Self::find(models, 1..=1) {
            Some(m) => Ok(common_of(&Block(&self.block(&m)?))),
            None => Ok(Common::default()),
        }
    }

    fn devices(&self, models: &[Model], common: &Common) -> Result<Vec<DeviceInfo>> {
        let name = common.model.clone().unwrap_or_else(|| "SunSpec".into());
        let mut out = vec![];
        if Self::find(models, 101..=103).is_some() {
            out.push(device("inverter", "solar.inverter", &["energy.power@1", "solar.inverter@1"], name.clone()));
        }
        let mut battery_inputs = false;
        if let Some(m) = Self::find(models, 160..=160) {
            for Input { id, name: input, .. } in mppt_inputs(&Block(&self.block(&m)?)) {
                if battery_input(&input).is_some() {
                    battery_inputs = true;
                } else {
                    out.push(device(format!("pv:{id}"), "solar.panel", &["solar.panel@1"], format!("Entrée {id} ({name})")));
                }
            }
        }
        if Self::find(models, 201..=204).is_some() {
            out.push(device("meter", "energy.meter", &["energy.power@1", "energy.meter@1"], format!("Compteur ({name})")));
        }
        if Self::find(models, 124..=124).is_some() {
            let traits: &[&str] = if battery_inputs { &["energy.battery@1", "energy.power@1"] } else { &["energy.battery@1"] };
            out.push(device("battery", "energy.battery", traits, format!("Batterie ({name})")));
            out.push(device("battery/reserve", "generic.number", &["generic.number@1"], "Réserve de la batterie"));
        }
        if out.is_empty() {
            return Err(Error::Unsupported("SunSpec device without an inverter, a meter or a battery".into()));
        }
        Ok(out)
    }

    fn states(&self, models: &[Model]) -> Result<Vec<(String, State)>> {
        let mut out = vec![];
        let now = host::now();
        let mut battery_w: Option<f64> = None;
        let mut panels = 0;
        if let Some(m) = Self::find(models, 160..=160) {
            let regs = self.block(&m)?;
            for Input { id, name, power, voltage, current, energy } in mppt_inputs(&Block(&regs)) {
                let w = power.unwrap_or(0.0);
                match battery_input(&name) {
                    Some(charges) => *battery_w.get_or_insert(0.0) += if charges { w } else { -w },
                    None => {
                        panels += 1;
                        let mut s = State::new();
                        s.insert("power".into(), json!(round1(w)));
                        if let Some(v) = voltage {
                            s.insert("voltage".into(), json!(round1(v)));
                        }
                        if let Some(a) = current {
                            s.insert("current".into(), json!((a * 100.0).round() / 100.0));
                        }
                        let reference = format!("pv:{id}");
                        s.insert("energy_today".into(), json!(energy.map(|e| today(&reference, self.tz, now, e)).unwrap_or(0.0)));
                        if let Some(e) = energy {
                            s.insert("energy_total".into(), json!((e * 1000.0).round() / 1000.0));
                        }
                        s.insert("inverter".into(), json!("inverter"));
                        s.insert("port".into(), json!(id));
                        out.push((format!("pv:{id}"), s));
                    }
                }
            }
        }
        if let Some(m) = Self::find(models, 101..=103) {
            let regs = self.block(&m)?;
            let b = Block(&regs);
            let mut s = State::new();
            s.insert("power".into(), json!(round1(b.signed(12, 13).unwrap_or(0.0).max(0.0))));
            if let Some(v) = b.unsigned(8, 11).filter(|v| *v > 0.0) {
                s.insert("voltage".into(), json!(round1(v)));
            }
            if let Some(a) = b.unsigned(0, 4) {
                s.insert("current".into(), json!((a * 100.0).round() / 100.0));
            }
            if let Some(f) = b.unsigned(14, 15).filter(|f| *f > 0.0) {
                s.insert("frequency".into(), json!((f * 100.0).round() / 100.0));
            }
            if let Some(t) = b.signed(31, 35) {
                s.insert("temperature".into(), json!(round1(t)));
            }
            let total = b.energy(22, 24).map(|wh| wh / 1000.0);
            s.insert("energy_today".into(), json!(total.map(|t| today("inverter", self.tz, now, t)).unwrap_or(0.0)));
            if let Some(t) = total {
                s.insert("energy_total".into(), json!((t * 1000.0).round() / 1000.0));
            }
            s.insert("panels".into(), json!(panels));
            out.push(("inverter".to_string(), s));
        }
        if let Some(m) = Self::find(models, 201..=204) {
            let regs = self.block(&m)?;
            let b = Block(&regs);
            let mut s = State::new();
            s.insert("power".into(), json!(round1(b.signed(16, 20).unwrap_or(0.0))));
            for (k, i) in [("power_a", 17), ("power_b", 18), ("power_c", 19)] {
                if let Some(w) = b.signed(i, 20).filter(|_| m.id >= 203) {
                    s.insert(k.into(), json!(round1(w)));
                }
            }
            if let Some(v) = b.signed(5, 13).filter(|v| *v > 0.0) {
                s.insert("voltage".into(), json!(round1(v)));
            }
            s.insert("energy_in".into(), json!(b.energy(44, 52).map(|wh| (wh / 1000.0 * 1000.0).round() / 1000.0).unwrap_or(0.0)));
            if let Some(e) = b.energy(36, 52) {
                s.insert("energy_out".into(), json!((e / 1000.0 * 1000.0).round() / 1000.0));
            }
            out.push(("meter".to_string(), s));
        }
        if let Some(m) = Self::find(models, 124..=124) {
            let regs = self.block(&m)?;
            let b = Block(&regs);
            let mut s = State::new();
            s.insert("soc".into(), json!(b.unsigned(6, 20).unwrap_or(0.0).round().clamp(0.0, 100.0) as i64));
            // ChaSt: 3 discharging, 4 charging; the power, when known, says better.
            let status = match (battery_w, b.u16(9)) {
                (Some(w), _) if w > IDLE_W => "charging",
                (Some(w), _) if w < -IDLE_W => "discharging",
                (Some(_), _) => "idle",
                (None, Some(4)) => "charging",
                (None, Some(3)) => "discharging",
                _ => "idle",
            };
            s.insert("status".into(), json!(status));
            if let Some(w) = battery_w {
                s.insert("power".into(), json!(round1(w)));
                s.insert("output_power".into(), json!(round1((-w).max(0.0))));
            }
            out.push(("battery".to_string(), s));
            let mut r = State::new();
            r.insert("value".into(), json!(b.unsigned(5, 19).map(f64::round).unwrap_or(0.0)));
            r.insert("min".into(), json!(0));
            r.insert("max".into(), json!(100));
            r.insert("step".into(), json!(1));
            r.insert("unit".into(), json!("%"));
            out.push(("battery/reserve".to_string(), r));
        }
        Ok(out)
    }

    fn set_reserve(&self, percent: f64) -> Result<()> {
        if !(0.0..=100.0).contains(&percent) {
            return Err(Error::Invalid(format!("reserve out of 0–100 %: {percent}")));
        }
        let models = self.models()?;
        let m = Self::find(&models, 124..=124).ok_or_else(|| Error::Unsupported("no SunSpec storage model (124)".into()))?;
        let regs = self.block(&m)?;
        let sf = Block(&regs).sf(19).unwrap_or(0);
        let raw = (percent / 10f64.powi(sf)).round();
        if !(0.0..=f64::from(u16::MAX)).contains(&raw) {
            return Err(Error::Invalid("reserve out of the register".into()));
        }
        self.write(m.unit, m.at + 5, raw as u16)
    }
}

fn parse_unit(v: &Value) -> Option<u8> {
    v.as_u64().or_else(|| v.as_str()?.trim().parse().ok()).and_then(|u| u8::try_from(u).ok()).filter(|u| *u <= 247)
}

impl Driver for SunSpec {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default();
        if !valid_host(host_) {
            return Err(Error::Invalid("invalid address".into()));
        }
        let port = config["port"].as_u64().or_else(|| config["port"].as_str()?.trim().parse().ok()).filter(|p| (1..=65535).contains(p)).unwrap_or(u64::from(PORT));
        let addr = if host_.contains(':') { host_.to_string() } else { format!("{host_}:{port}") };
        let mut units = vec![parse_unit(&config["unit"]).unwrap_or(1)];
        if let Some(meter) = parse_unit(&config["meter_unit"]).filter(|m| !units.contains(m)) {
            units.push(meter);
        }
        let tz = config["timezone"].as_str().and_then(|t| t.parse().ok()).unwrap_or(chrono_tz::Europe::Paris);
        Ok(SunSpec { addr, units, tz, transaction: Cell::new(0), models: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        *self.models.borrow_mut() = None;
        let models = self.models()?;
        let common = self.common(&models)?;
        let devices = self.devices(&models, &common)?;
        let model = [common.manufacturer.clone(), common.model.clone()].into_iter().flatten().collect::<Vec<_>>().join(" ");
        Ok(Described { model: if model.is_empty() { "SunSpec".into() } else { model }, firmware: common.version.clone(), devices, identity: common.serial.clone() })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let models = self.models()?;
        self.states(&models)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        match (reference, trait_name, action) {
            ("battery/reserve", "generic.number", "set") => {
                let v = params.get("value").and_then(Value::as_f64).ok_or_else(|| Error::Invalid("value expected".into()))?;
                self.set_reserve(v)
            }
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    fn diagnostic(&self) -> Result<Value> {
        let models = self.models()?;
        let common = self.common(&models)?;
        Ok(json!({
            "manufacturer": common.manufacturer,
            "model": common.model,
            "version": common.version,
            "models": models.iter().map(|m| json!({"id": m.id, "unit": m.unit, "at": m.at, "len": m.len})).collect::<Vec<_>>(),
        }))
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let me = SunSpec::open(json!({"host": host_}), None).ok()?;
        let models = me.chain(1).ok()?;
        let common = me.common(&models).ok()?;
        let model = [common.manufacturer.clone(), common.model.clone()].into_iter().flatten().collect::<Vec<_>>().join(" ");
        Some(Found { model: if model.is_empty() { "SunSpec".into() } else { model }, device_id: common.serial, firmware: common.version, port: Some(PORT), ..Found::default() })
    }
}

module!(SunSpec);

#[cfg(test)]
mod tests;
