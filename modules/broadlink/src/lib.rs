//! Broadlink, on the local network: UDP port 80, each message encrypted with AES-128-CBC. The key
//! every device knows opens the session (`auth`), which gives the key of the session; no account,
//! no cloud. The protocol is the one of python-broadlink (Home Assistant).
//!
//! - Plugs (SP mini, SP2, SP3, SP3S, SP4…): `plug`, a relay, with its power when it measures it.
//! - Power strips (MP1): `outlet:1` to `outlet:4`.
//! - A1, and the RM pro and RM4 with their sensor: `sensor`, temperature and humidity.
//! - RM remotes: `learner` learns the codes (infrared, and radio on the RM pro and RM4 pro); each
//!   device they drive (a TV, a fan) is `remote:<id>` with its buttons (see [remotes]). Codes
//!   learned elsewhere come in by the form (`codes`); a button with several codes (a toggle)
//!   sends the next one at each press.
//!
//! The hardware is found by its hello, sent to the network by Breezone (`discovery.udp`).

use aes::cipher::{BlockModeDecrypt, BlockModeEncrypt, KeyIvInit};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use breezone_module_sdk::{device, host, json, module, Described, DeviceInfo, Driver, Error, Found, Result, State, Value};
use std::cell::RefCell;

mod remotes;
#[cfg(test)]
mod tests;

use remotes::{Button, Imported, Learning};

const PORT: u16 = 80;
/// The key and vector every device starts with.
const KEY: [u8; 16] = [0x09, 0x76, 0x28, 0x34, 0x3f, 0xe9, 0x9e, 0x23, 0x76, 0x5c, 0x15, 0x13, 0xac, 0xcf, 0x8b, 0x02];
const IV: [u8; 16] = [0x56, 0x2e, 0x17, 0x99, 0x6d, 0x09, 0x3d, 0x28, 0xdd, 0xb3, 0xba, 0x69, 0x5d, 0x2e, 0x6f, 0x58];
const MAGIC: [u8; 8] = [0x5a, 0xa5, 0xaa, 0x55, 0x5a, 0xa5, 0xaa, 0x55];
const ANSWER_MS: u32 = 1500;
const TRIES: usize = 3;
/// What a command says when the device forgot the session (logged out, key expired).
const EXPIRED: &str = "session expired";
/// How long the device listens for a code or searches a frequency, in seconds.
const LEARN_S: i64 = 30;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Family {
    Sp1,
    Sp2,
    Sp2s,
    Sp3,
    Sp3s,
    Sp4,
    Sp4b,
    Mp1,
    A1,
    RmMini,
    RmPro,
    RmMiniB,
    Rm4Mini,
    Rm4Pro,
}

impl Family {
    fn plug(self) -> bool {
        matches!(self, Family::Sp1 | Family::Sp2 | Family::Sp2s | Family::Sp3 | Family::Sp3s | Family::Sp4 | Family::Sp4b)
    }
    fn remote(self) -> bool {
        matches!(self, Family::RmMini | Family::RmPro | Family::RmMiniB | Family::Rm4Mini | Family::Rm4Pro)
    }
    /// Its commands framed with their length (RM mini 3 of the new firmware, RM4).
    fn framed(self) -> bool {
        matches!(self, Family::RmMiniB | Family::Rm4Mini | Family::Rm4Pro)
    }
    /// It learns radio codes too.
    fn radio(self) -> bool {
        matches!(self, Family::RmPro | Family::Rm4Pro)
    }
    fn measures_power(self) -> bool {
        matches!(self, Family::Sp2s | Family::Sp3s | Family::Sp4b)
    }
}

include!("models.rs");

fn model(devtype: u16) -> Option<(Family, &'static str)> {
    MODELS.iter().find(|(d, _, _)| *d == devtype).map(|(_, f, m)| (*f, *m))
}

fn checksum(data: &[u8]) -> u16 {
    (data.iter().fold(0xbeaf_u32, |s, b| s + u32::from(*b)) & 0xffff) as u16
}

fn valid_host(host: &str) -> bool {
    !host.is_empty() && host.len() <= 253 && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
}

fn mac_text(mac: &[u8; 6]) -> String {
    mac.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(":")
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let t = text.trim();
    if !t.len().is_multiple_of(2) {
        return None;
    }
    (0..t.len()).step_by(2).map(|i| u8::from_str_radix(t.get(i..i + 2)?, 16).ok()).collect()
}

/// The hello Breezone sends (that of `discovery.udp` in the manifest): a date, no address (the
/// device answers where it comes from), command 6.
pub fn hello() -> Vec<u8> {
    let mut p = vec![0u8; 0x30];
    p[0x0c..0x0e].copy_from_slice(&2026_u16.to_le_bytes());
    p[0x0f] = 12;
    p[0x10] = 26;
    p[0x11] = 4;
    p[0x12] = 1;
    p[0x13] = 1;
    p[0x26] = 6;
    let c = checksum(&p);
    p[0x20..0x22].copy_from_slice(&c.to_le_bytes());
    p
}

/// What a device says of itself in answer to a hello.
#[derive(Debug, Clone, PartialEq)]
struct Hello {
    devtype: u16,
    mac: [u8; 6],
    name: String,
    locked: bool,
}

fn parse_hello(resp: &[u8]) -> Option<Hello> {
    // An answer to a command starts with the magic bytes; one to a hello does not.
    if resp.len() < 0x40 || resp.starts_with(&MAGIC) {
        return None;
    }
    let devtype = u16::from_le_bytes([resp[0x34], resp[0x35]]);
    let mut mac = [0u8; 6];
    for (i, b) in resp[0x3a..0x40].iter().rev().enumerate() {
        mac[i] = *b;
    }
    let name_bytes = resp.get(0x40..).unwrap_or_default();
    let name = String::from_utf8_lossy(name_bytes.split(|b| *b == 0).next().unwrap_or_default()).trim().to_string();
    Some(Hello { devtype, mac, name, locked: resp.get(0x7f).is_some_and(|b| *b != 0) })
}

fn encrypt(key: &[u8; 16], plain: &[u8]) -> Vec<u8> {
    let mut buf = plain.to_vec();
    buf.resize(plain.len().div_ceil(16) * 16, 0);
    let len = buf.len();
    cbc::Encryptor::<aes::Aes128>::new(key.into(), &IV.into()).encrypt_padded::<cbc::cipher::block_padding::NoPadding>(&mut buf, len).map(|c| c.to_vec()).unwrap_or_default()
}

fn decrypt(key: &[u8; 16], cipher: &[u8]) -> Vec<u8> {
    let mut buf = cipher[..cipher.len() / 16 * 16].to_vec();
    cbc::Decryptor::<aes::Aes128>::new(key.into(), &IV.into()).decrypt_padded::<cbc::cipher::block_padding::NoPadding>(&mut buf).map(|p| p.to_vec()).unwrap_or_default()
}

/// What the device said of a message: refused with its code, or its payload decrypted.
fn opened(key: &[u8; 16], resp: &[u8]) -> std::result::Result<Vec<u8>, i16> {
    let code = i16::from_le_bytes([resp[0x22], resp[0x23]]);
    if code != 0 {
        return Err(code);
    }
    Ok(decrypt(key, resp.get(0x38..).unwrap_or_default()))
}

/// An answer that is whole: long enough and its checksum right.
fn whole(resp: &[u8]) -> bool {
    if resp.len() < 0x38 {
        return false;
    }
    let told = u16::from_le_bytes([resp[0x20], resp[0x21]]);
    let mut copy = resp.to_vec();
    copy[0x20] = 0;
    copy[0x21] = 0;
    checksum(&copy) == told
}

/// A session with one device: its key and id once `auth` is done.
#[derive(Debug, Clone)]
struct Session {
    subscription: u32,
    devtype: u16,
    family: Family,
    model: &'static str,
    mac: [u8; 6],
    name: String,
    id: u32,
    key: [u8; 16],
    count: u16,
}

impl Session {
    fn packet(&mut self, kind: u16, payload: &[u8]) -> Vec<u8> {
        self.count = (self.count.wrapping_add(1)) | 0x8000;
        let mut p = vec![0u8; 0x38];
        p[..8].copy_from_slice(&MAGIC);
        p[0x24..0x26].copy_from_slice(&self.devtype.to_le_bytes());
        p[0x26..0x28].copy_from_slice(&kind.to_le_bytes());
        p[0x28..0x2a].copy_from_slice(&self.count.to_le_bytes());
        for (i, b) in self.mac.iter().rev().enumerate() {
            p[0x2a + i] = *b;
        }
        p[0x30..0x34].copy_from_slice(&self.id.to_le_bytes());
        p[0x34..0x36].copy_from_slice(&checksum(payload).to_le_bytes());
        p.extend(encrypt(&self.key, payload));
        let c = checksum(&p);
        p[0x20..0x22].copy_from_slice(&c.to_le_bytes());
        p
    }
}

/// The codes of a file (`{"data": {device: {command: code or [codes]}}}`, the format of python-broadlink's users), or of
/// its `data` alone, or of one device (`{command: code}`, put in « Télécommande »); codes in base64.
fn codes_of(text: &str) -> std::result::Result<Vec<Imported>, String> {
    if text.trim().is_empty() {
        return Ok(vec![]);
    }
    let v: Value = serde_json_from(text)?;
    let data = if v.get("data").is_some_and(Value::is_object) { &v["data"] } else { &v };
    let Some(map) = data.as_object() else { return Err("the codes are not a JSON object".into()) };
    let decode = |c: &Value| -> Option<Vec<Vec<u8>>> {
        let list: Vec<&Value> = match c {
            Value::Array(a) => a.iter().collect(),
            other => vec![other],
        };
        let packets: Vec<Vec<u8>> = list.iter().filter_map(|c| STANDARD.decode(c.as_str()?.trim()).ok()).filter(|p| p.len() >= 4).collect();
        (!packets.is_empty() && packets.len() == list.len()).then_some(packets)
    };
    let short = |t: &str| t.trim().chars().take(remotes::MAX_NAME).collect::<String>();
    let mut out = vec![];
    let mut bad = vec![];
    let mut add = |dev: &str, cmd: &str, c: &Value| match decode(c) {
        Some(packets) if !dev.trim().is_empty() && !cmd.trim().is_empty() => out.push((short(dev), short(cmd), packets)),
        _ => bad.push(cmd.to_string()),
    };
    for (k, val) in map {
        match val.as_object() {
            Some(commands) => commands.iter().for_each(|(cmd, c)| add(k, cmd, c)),
            None => add("Télécommande", k, val),
        }
    }
    if !bad.is_empty() {
        return Err(format!("codes not in base64: {}", bad.join(", ")));
    }
    out.truncate(remotes::MAX_BUTTONS);
    Ok(out)
}

fn serde_json_from(text: &str) -> std::result::Result<Value, String> {
    breezone_module_sdk::serde_json::from_str(text).map_err(|e| format!("the codes are not JSON: {e}"))
}

/// The JSON state of an SP4 (`flag` 1: read, 2: write), framed the way of its type.
fn sp4_message(family: Family, flag: u8, state: &Value) -> Vec<u8> {
    let data = state.to_string().into_bytes();
    let len = data.len() as u32;
    if family == Family::Sp4b {
        let mut p = vec![0u8; 14];
        p[0..2].copy_from_slice(&((12 + data.len()) as u16).to_le_bytes());
        p[2..4].copy_from_slice(&0xa5a5_u16.to_le_bytes());
        p[4..6].copy_from_slice(&0x5a5a_u16.to_le_bytes());
        p[8] = flag;
        p[9] = 0x0b;
        p[10..14].copy_from_slice(&len.to_le_bytes());
        p.extend(&data);
        let c = checksum(&p[2..]);
        p[6..8].copy_from_slice(&c.to_le_bytes());
        p
    } else {
        let mut p = vec![0u8; 12];
        p[0..2].copy_from_slice(&0xa5a5_u16.to_le_bytes());
        p[2..4].copy_from_slice(&0x5a5a_u16.to_le_bytes());
        p[6] = flag;
        p[7] = 0x0b;
        p[8..12].copy_from_slice(&len.to_le_bytes());
        p.extend(&data);
        let c = checksum(&p);
        p[4..6].copy_from_slice(&c.to_le_bytes());
        p
    }
}

fn sp4_state(family: Family, payload: &[u8]) -> Value {
    let (at, from) = if family == Family::Sp4b { (0x0a, 0x0e) } else { (0x08, 0x0c) };
    let Some(len) = payload.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize) else { return Value::Null };
    payload.get(from..from + len).and_then(|j| breezone_module_sdk::serde_json::from_slice(j).ok()).unwrap_or(Value::Null)
}

/// Two decimal digits per byte (`0x12 0x34` → 1234), the way the SP3S tells its power.
fn bcd(bytes: &[u8]) -> Option<u64> {
    bytes.iter().try_fold(0_u64, |n, b| ((b >> 4) < 10 && (b & 0x0f) < 10).then(|| n * 100 + u64::from(b >> 4) * 10 + u64::from(b & 0x0f)))
}

fn mp1_message(code: u8, mask: u8, on: bool) -> Vec<u8> {
    let mut p = vec![0u8; 16];
    p[2] = 0xa5;
    p[3] = 0xa5;
    p[4] = 0x5a;
    p[5] = 0x5a;
    p[7] = 0xc0;
    if code == 2 {
        p[0] = 0x0d;
        p[6] = 0xb2_u8.wrapping_add(if on { mask << 1 } else { mask });
        p[8] = 0x02;
        p[0x0a] = 0x03;
        p[0x0d] = mask;
        p[0x0e] = if on { mask } else { 0 };
    } else {
        p[0] = 0x0a;
        p[6] = 0xae;
        p[8] = 0x01;
    }
    p
}

pub struct Broadlink {
    host: String,
    device_id: Option<String>,
    /// The codes of the form and their text, merged into the devices at the first need.
    codes_text: String,
    codes: Vec<Imported>,
    imported: RefCell<bool>,
    session: RefCell<Option<Session>>,
    /// Whether the remote has a sensor that answers (RM4 with its cable, RM pro), once asked.
    sensor: RefCell<Option<bool>>,
}

/// What the device refused, said to the user.
fn refused(code: i16) -> Error {
    match code {
        -1 | -7 => Error::Unreachable("the Broadlink device refused Breezone: unlock it in the Broadlink app (device properties, « Lock device » off)".into()),
        -4 => Error::Unsupported("this Broadlink device does not know this command".into()),
        -5 => Error::Unsupported("the Broadlink device's memory is full".into()),
        c => Error::Unreachable(format!("the Broadlink device answered the error {c}")),
    }
}

impl Broadlink {
    /// One message and its answer (whole, of the same count), tried three times.
    fn exchange(&self, s: &Session, packet: &[u8], count: Option<u16>) -> Result<Vec<u8>> {
        for _ in 0..TRIES {
            host::send(s.subscription, packet)?;
            while let Ok(resp) = host::receive(s.subscription, ANSWER_MS) {
                let same = count.is_none_or(|c| resp.get(0x28..0x2a) == Some(&c.to_le_bytes()[..]));
                if whole(&resp) && same {
                    return Ok(resp);
                }
            }
        }
        Err(Error::Unreachable(format!("the Broadlink device at {} does not answer", self.host)))
    }

    /// The device's hello, then its session (`auth`).
    fn connect(&self) -> Result<Session> {
        let subscription = host::udp(&format!("udp://{}:{PORT}", self.host))?;
        let said = (0..TRIES).find_map(|_| {
            host::send(subscription, &hello()).ok()?;
            std::iter::from_fn(|| host::receive(subscription, ANSWER_MS).ok()).find_map(|r| parse_hello(&r))
        });
        let Some(h) = said else {
            host::unsubscribe(subscription);
            return Err(Error::Unreachable(format!("no Broadlink device answers at {}", self.host)));
        };
        if let Some(expected) = &self.device_id {
            let mac = mac_text(&h.mac);
            if *expected != mac {
                host::unsubscribe(subscription);
                return Err(Error::Invalid(format!("another Broadlink device answers at this address ({mac}): scan the network again")));
            }
        }
        let Some((family, model)) = model(h.devtype) else {
            host::unsubscribe(subscription);
            return Err(Error::Unsupported(format!("Broadlink device of type 0x{:04x}, not supported yet", h.devtype)));
        };
        if h.locked {
            host::unsubscribe(subscription);
            return Err(refused(-7));
        }
        let mut s = Session { subscription, devtype: h.devtype, family, model, mac: h.mac, name: h.name, id: 0, key: KEY, count: 0x8000 | (host::now() as u16) };
        let mut auth = vec![0u8; 0x50];
        auth[0x04..0x14].fill(0x31);
        auth[0x1e] = 0x01;
        auth[0x2d] = 0x01;
        auth[0x30..0x36].copy_from_slice(b"Test 1");
        let packet = s.packet(0x65, &auth);
        let resp = self.exchange(&s, &packet, None).inspect_err(|_| host::unsubscribe(subscription))?;
        let payload = opened(&s.key, &resp).map_err(|c| {
            host::unsubscribe(subscription);
            refused(c)
        })?;
        if payload.len() < 0x14 {
            host::unsubscribe(subscription);
            return Err(Error::Unreachable("the Broadlink device gave no key".into()));
        }
        s.id = u32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]);
        s.key.copy_from_slice(&payload[0x04..0x14]);
        Ok(s)
    }

    /// `f` with the session (opened if need be); a new one once if the device forgot it, none kept
    /// after a device that stopped answering.
    fn with_session<T>(&self, f: impl Fn(&Self, &mut Session) -> Result<T>) -> Result<T> {
        let mut slot = self.session.borrow_mut();
        let mut fresh_tried = false;
        loop {
            let mut s = match slot.take() {
                Some(s) => s,
                None => {
                    fresh_tried = true;
                    self.connect()?
                }
            };
            match f(self, &mut s) {
                Err(Error::Unreachable(m)) if m == EXPIRED && !fresh_tried => host::unsubscribe(s.subscription),
                Err(Error::Unreachable(m)) if m == EXPIRED => {
                    host::unsubscribe(s.subscription);
                    return Err(refused(-2));
                }
                Err(e @ Error::Unreachable(_)) => {
                    host::unsubscribe(s.subscription);
                    return Err(e);
                }
                other => {
                    *slot = Some(s);
                    return other;
                }
            }
        }
    }

    /// A command (0x6a, or `kind`): its payload decrypted, or the error the device answered (a
    /// session it forgot is an error of the call).
    fn command_or_code(&self, s: &mut Session, kind: u16, payload: &[u8]) -> Result<std::result::Result<Vec<u8>, i16>> {
        let packet = s.packet(kind, payload);
        let resp = self.exchange(s, &packet, Some(s.count))?;
        match opened(&s.key, &resp) {
            Err(-2 | -7) => Err(Error::Unreachable(EXPIRED.into())),
            other => Ok(other),
        }
    }

    fn command(&self, s: &mut Session, kind: u16, payload: &[u8]) -> Result<Vec<u8>> {
        self.command_or_code(s, kind, payload)?.map_err(refused)
    }

    /// A command of a remote, framed its way: what it answered after its header, or the error it
    /// answered (no code learned yet).
    fn remote_or_code(&self, s: &mut Session, code: u32, data: &[u8]) -> Result<std::result::Result<Vec<u8>, i16>> {
        let mut p = vec![];
        if s.family.framed() {
            p.extend(((data.len() + 4) as u16).to_le_bytes());
        }
        p.extend(code.to_le_bytes());
        p.extend(data);
        let framed = s.family.framed();
        Ok(self.command_or_code(s, 0x6a, &p)?.map(|payload| {
            if framed {
                let len = payload.get(..2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize).unwrap_or(0);
                payload.get(6..(len + 2).min(payload.len())).unwrap_or_default().to_vec()
            } else {
                payload.get(4..).unwrap_or_default().to_vec()
            }
        }))
    }

    fn remote(&self, s: &mut Session, code: u32, data: &[u8]) -> Result<Vec<u8>> {
        self.remote_or_code(s, code, data)?.map_err(refused)
    }

    /// The devices it drives by codes, those of the form merged in once.
    fn remotes(&self) -> Result<Vec<remotes::Remote>> {
        if !*self.imported.borrow() {
            remotes::import(&self.codes_text, &self.codes)?;
            *self.imported.borrow_mut() = true;
        }
        Ok(remotes::load())
    }

    /// The remote of this session, or why not.
    fn rm(s: &Session) -> Result<()> {
        if s.family.remote() {
            Ok(())
        } else {
            Err(Error::Invalid("not a Broadlink remote".into()))
        }
    }

    /// Starts learning a code for a button of a device (made if new).
    fn learn(&self, params: &State) -> Result<()> {
        let remote = remotes::name(params.get("remote"), "device")?;
        let button = remotes::name(params.get("button"), "button")?;
        let radio = params.get("radio").and_then(Value::as_bool).unwrap_or(false);
        let toggle = params.get("toggle").and_then(Value::as_bool).unwrap_or(false);
        let all = self.remotes()?;
        let known = all.iter().find(|r| r.name.to_lowercase() == remote.to_lowercase());
        if toggle && known.and_then(|r| r.button(&button)).is_none() {
            return Err(Error::Invalid(format!("{remote} has no button {button} yet: learn its first code")));
        }
        if !toggle && known.is_none_or(|r| r.button(&button).is_none()) && remotes::count(&all) >= remotes::MAX_BUTTONS {
            return Err(Error::Invalid(format!("{} buttons at most", remotes::MAX_BUTTONS)));
        }
        self.with_session(|me, s| {
            Broadlink::rm(s)?;
            if Learning::load().is_some_and(|l| l.step == "sweeping") {
                let _ = me.remote_or_code(s, 0x1e, &[]);
                Learning::clear();
            }
            if radio && !s.family.radio() {
                return Err(Error::Unsupported(format!("the Broadlink {} learns infrared codes only", s.model)));
            }
            me.remote(s, if radio { 0x19 } else { 3 }, &[])?;
            let mut l = Learning {
                step: String::new(),
                remote: known.map_or(remote.clone(), |r| r.name.clone()),
                button: button.clone(),
                radio,
                toggle,
                since: 0,
                frequency: vec![],
                code: vec![],
            };
            l.go(if radio { "sweeping" } else { "listening" });
            Ok(())
        })
    }

    /// Asks the device where the learning is: a frequency found, a code received, or the time up.
    fn check(&self) -> Result<()> {
        if !Learning::load().is_some_and(|l| l.waiting()) {
            return Ok(());
        }
        self.with_session(|me, s| {
            Broadlink::rm(s)?;
            let Some(mut l) = Learning::load() else { return Ok(()) };
            let late = host::now() - l.since > LEARN_S;
            match l.step.as_str() {
                "sweeping" => {
                    let found = me.remote_or_code(s, 0x1a, &[])?.ok().filter(|d| d.first() == Some(&1));
                    match found {
                        Some(d) => {
                            l.frequency = d.get(1..5).map(<[u8]>::to_vec).unwrap_or_default();
                            me.remote(s, 0x1b, &l.frequency.clone())?;
                            l.go("press");
                        }
                        None if late => {
                            let _ = me.remote_or_code(s, 0x1e, &[]);
                            l.go("failed");
                        }
                        None => {}
                    }
                }
                _ => match me.remote_or_code(s, 4, &[])?.ok().filter(|d| d.len() >= 4 && d.iter().any(|b| *b != 0)) {
                    Some(code) => {
                        l.code = code;
                        l.go("received");
                    }
                    None if late => l.go("failed"),
                    None => {}
                },
            }
            Ok(())
        })
    }

    /// Keeps the code received under its button (the next code of a toggle, or the only one).
    fn save_learned(&self) -> Result<()> {
        let Some(l) = Learning::load().filter(|l| l.step == "received") else { return Err(Error::Invalid("no code received to save".into())) };
        let mut all = self.remotes()?;
        let r = remotes::named(&mut all, &l.remote);
        match r.buttons.iter_mut().find(|b| b.name == l.button) {
            Some(b) if l.toggle => b.packets.push(l.code.clone()),
            Some(b) => b.packets = vec![l.code.clone()],
            None => r.buttons.push(Button { name: l.button.clone(), packets: vec![l.code.clone()] }),
        }
        remotes::save(r)?;
        remotes::save_index(&all);
        Learning::clear();
        Ok(())
    }

    /// An action on the buttons of a device it drives by codes.
    fn on_remote(&self, id: &str, action: &str, params: &State) -> Result<()> {
        let mut all = self.remotes()?;
        let at = all.iter().position(|r| r.id == id).ok_or_else(|| Error::Invalid(format!("unknown device remote:{id}")))?;
        let button = remotes::name(params.get("button"), "button")?;
        let r = &mut all[at];
        let Some(b) = r.button(&button).cloned() else { return Err(Error::Invalid(format!("{} has no button {button}", r.name))) };
        match action {
            "press" => {
                let packet = remotes::next_packet(r, &b);
                self.with_session(|me, s| {
                    Broadlink::rm(s)?;
                    me.remote(s, 2, &packet).map(|_| ())
                })
            }
            "rename" => {
                let to = remotes::name(params.get("to"), "new name")?;
                if to != button && r.button(&to).is_some() {
                    return Err(Error::Invalid(format!("{} already has a button {to}", r.name)));
                }
                if let Some(x) = r.buttons.iter_mut().find(|x| x.name == button) {
                    x.name = to;
                }
                host::store_set(&format!("next:{}/{button}", r.id), None);
                remotes::save(r)
            }
            "delete" => {
                r.buttons.retain(|x| x.name != button);
                host::store_set(&format!("next:{}/{button}", r.id), None);
                if r.buttons.is_empty() {
                    remotes::forget(r);
                    all.remove(at);
                } else {
                    remotes::save(r)?;
                }
                remotes::save_index(&all);
                Ok(())
            }
            _ => Err(Error::Invalid(format!("unknown action remote.codes.{action}"))),
        }
    }

    fn plug_state(&self, s: &mut Session) -> Result<State> {
        let mut out = State::new();
        match s.family {
            Family::Sp1 => {}
            Family::Sp4 | Family::Sp4b => {
                let st = sp4_state(s.family, &self.command(s, 0x6a, &sp4_message(s.family, 1, &json!({})))?);
                out.insert("on".into(), json!(st["pwr"].as_i64().unwrap_or(0) != 0));
                if let Some(p) = st["power"].as_f64().filter(|p| *p >= 0.0 && s.family == Family::Sp4b) {
                    out.insert("power".into(), json!((p / 10.0).round() / 100.0));
                }
            }
            _ => {
                let mut ask = vec![0u8; 16];
                ask[0] = 1;
                let payload = self.command(s, 0x6a, &ask)?;
                out.insert("on".into(), json!(payload.get(4).is_some_and(|b| b & 1 != 0)));
                if s.family == Family::Sp2s {
                    let mut ask = vec![0u8; 16];
                    ask[0] = 4;
                    let p = self.command(s, 0x6a, &ask)?;
                    if let Some(b) = p.get(4..7) {
                        let mw = u32::from_le_bytes([b[0], b[1], b[2], 0]);
                        out.insert("power".into(), json!(f64::from(mw) / 1000.0));
                    }
                } else if s.family == Family::Sp3s {
                    let p = self.command(s, 0x6a, &[8, 0, 254, 1, 5, 1, 0, 0, 0, 45])?;
                    if let Some(n) = p.get(5..8).and_then(|b| bcd(&[b[2], b[1], b[0]])) {
                        out.insert("power".into(), json!(n as f64 / 100.0));
                    }
                }
            }
        }
        Ok(out)
    }

    fn set_plug(&self, s: &mut Session, on: bool) -> Result<()> {
        match s.family {
            Family::Sp1 => {
                self.command(s, 0x66, &[u8::from(on), 0, 0, 0])?;
            }
            Family::Sp4 | Family::Sp4b => {
                self.command(s, 0x6a, &sp4_message(s.family, 2, &json!({"pwr": u8::from(on)})))?;
            }
            family => {
                // The SP3 keeps its night light in the same byte.
                let night = if family == Family::Sp3 {
                    let mut ask = vec![0u8; 16];
                    ask[0] = 1;
                    self.command(s, 0x6a, &ask)?.get(4).map_or(0, |b| b & 2)
                } else {
                    0
                };
                let mut set = vec![0u8; 16];
                set[0] = 2;
                set[4] = night | u8::from(on);
                self.command(s, 0x6a, &set)?;
            }
        }
        Ok(())
    }

    fn outlets(&self, s: &mut Session) -> Result<u8> {
        Ok(self.command(s, 0x6a, &mp1_message(1, 0, false))?.get(0x0e).copied().unwrap_or(0))
    }

    /// Temperature and humidity, of an A1 or of a remote with its sensor.
    fn sensors(&self, s: &mut Session) -> Result<Option<State>> {
        let (t, h) = match s.family {
            Family::A1 => {
                let d = self.command(s, 0x6a, &[1])?;
                let Some(d) = d.get(4..8) else { return Ok(None) };
                (f64::from(d[0]) + f64::from(d[1]) / 10.0, Some(f64::from(d[2]) + f64::from(d[3]) / 10.0))
            }
            Family::RmPro => {
                let d = self.remote(s, 1, &[])?;
                let Some(d) = d.get(..2) else { return Ok(None) };
                (f64::from(d[0] as i8) + f64::from(d[1] as i8) / 10.0, None)
            }
            Family::Rm4Mini | Family::Rm4Pro => {
                let d = self.remote(s, 0x24, &[])?;
                let Some(d) = d.get(..4) else { return Ok(None) };
                (f64::from(d[0] as i8) + f64::from(d[1] as i8) / 100.0, Some(f64::from(d[2]) + f64::from(d[3]) / 100.0))
            }
            _ => return Ok(None),
        };
        // An RM4 without its cable says 0 °C and 0 %.
        if t == 0.0 && h.is_none_or(|h| h == 0.0) {
            return Ok(None);
        }
        let mut out = State::new();
        out.insert("temperature".into(), json!((t * 10.0).round() / 10.0));
        if let Some(h) = h {
            out.insert("humidity".into(), json!((h * 10.0).round() / 10.0));
        }
        Ok(Some(out))
    }

    /// Whether this remote has a sensor that answers (asked once).
    fn has_sensor(&self, s: &mut Session) -> bool {
        if let Some(known) = *self.sensor.borrow() {
            return known;
        }
        let known = matches!(s.family, Family::A1) || (matches!(s.family, Family::RmPro | Family::Rm4Mini | Family::Rm4Pro) && self.sensors(s).ok().flatten().is_some());
        *self.sensor.borrow_mut() = Some(known);
        known
    }
}

impl Driver for Broadlink {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default().to_string();
        if !valid_host(&host_) {
            return Err(Error::Invalid("invalid Broadlink address".into()));
        }
        let device_id = config["device_id"].as_str().filter(|d| !d.is_empty()).map(str::to_ascii_lowercase);
        let codes_text = config["codes"].as_str().unwrap_or_default().to_string();
        let codes = codes_of(&codes_text).map_err(Error::Invalid)?;
        Ok(Broadlink { host: host_, device_id, codes_text, codes, imported: RefCell::new(false), session: RefCell::new(None), sensor: RefCell::new(None) })
    }

    fn describe(&self) -> Result<Described> {
        let (family, model, name, mac, sensor) = self.with_session(|me, s| Ok((s.family, s.model, s.name.clone(), s.mac, me.has_sensor(s))))?;
        let name = if name.is_empty() { format!("Broadlink {model}") } else { name };
        let mut devices: Vec<DeviceInfo> = vec![];
        if family.plug() {
            let traits: &[&str] = if family.measures_power() { &["switch.relay@1", "energy.power@1"] } else { &["switch.relay@1"] };
            devices.push(device("plug", "switch.relay", traits, name.clone()));
        }
        if family == Family::Mp1 {
            for n in 1..=4 {
                devices.push(device(format!("outlet:{n}"), "switch.relay", &["switch.relay@1"], format!("{name} · prise {n}")));
            }
        }
        if sensor {
            devices.push(device("sensor", "environment.sensor", &["environment.sensor@1"], format!("{name} · ambiance")));
        }
        if family.remote() {
            devices.push(device("learner", "remote.learner", &["remote.learner@1"], name.clone()));
            for r in self.remotes()? {
                devices.push(device(r.reference(), "remote.codes", &["remote.codes@1"], r.name.clone()));
            }
        }
        Ok(Described { model: format!("Broadlink {model}"), firmware: None, devices, identity: Some(mac_text(&mac)) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.with_session(|me, s| {
            let mut out = vec![];
            if s.family.plug() {
                let st = me.plug_state(s)?;
                if !st.is_empty() {
                    out.push(("plug".to_string(), st));
                }
            }
            if s.family == Family::Mp1 {
                let bits = me.outlets(s)?;
                for n in 1..=4_u8 {
                    let mut st = State::new();
                    st.insert("on".into(), json!(bits & (1 << (n - 1)) != 0));
                    out.push((format!("outlet:{n}"), st));
                }
            }
            if me.has_sensor(s) {
                if let Some(st) = me.sensors(s)? {
                    out.push(("sensor".to_string(), st));
                }
            }
            if s.family.remote() {
                let all = me.remotes()?;
                let mut learner = State::new();
                learner.insert("remotes".into(), json!(all.iter().map(|r| r.name.clone()).collect::<Vec<_>>()));
                // A learning left alone (the page closed) ends when the device stops listening.
                let learning = Learning::load().filter(|l| !(l.waiting() && host::now() - l.since > 2 * LEARN_S));
                learner.insert("learning".into(), json!(learning.as_ref().map(|l| l.step.clone())));
                learner.insert("learning_remote".into(), json!(learning.as_ref().map(|l| l.remote.clone())));
                learner.insert("learning_button".into(), json!(learning.as_ref().map(|l| l.button.clone())));
                out.push(("learner".to_string(), learner));
                for r in &all {
                    let mut st = State::new();
                    st.insert("buttons".into(), json!(r.buttons.iter().map(|b| b.name.clone()).collect::<Vec<_>>()));
                    out.push((r.reference(), st));
                }
            }
            Ok(out)
        })
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        match (reference, trait_name, action) {
            (r, "switch.relay", "set") => {
                let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("on: true or false".into()))?;
                if r == "plug" {
                    return self.with_session(|me, s| if s.family.plug() { me.set_plug(s, on) } else { Err(Error::Invalid("not a plug".into())) });
                }
                let n: u8 = r.strip_prefix("outlet:").and_then(|n| n.parse().ok()).filter(|n| (1..=4).contains(n)).ok_or_else(|| Error::Invalid(format!("unknown device {r}")))?;
                self.with_session(|me, s| {
                    if s.family != Family::Mp1 {
                        return Err(Error::Invalid("not a power strip".into()));
                    }
                    me.command(s, 0x6a, &mp1_message(2, 1 << (n - 1), on)).map(|_| ())
                })
            }
            ("learner", "remote.learner", "learn") => self.learn(params),
            ("learner", "remote.learner", "check") => self.check(),
            ("learner", "remote.learner", "test") => {
                let Some(l) = Learning::load().filter(|l| l.step == "received") else { return Err(Error::Invalid("no code received to try".into())) };
                self.with_session(|me, s| {
                    Broadlink::rm(s)?;
                    me.remote(s, 2, &l.code).map(|_| ())
                })
            }
            ("learner", "remote.learner", "save") => self.save_learned(),
            ("learner", "remote.learner", "cancel") => {
                if Learning::load().is_some_and(|l| l.step == "sweeping") {
                    let _ = self.with_session(|me, s| me.remote_or_code(s, 0x1e, &[]).map(|_| ()));
                }
                Learning::clear();
                Ok(())
            }
            (r, "remote.codes", a) if r.starts_with("remote:") => self.on_remote(&r["remote:".len()..], a, params),
            _ => Err(Error::Invalid(format!("unknown action {trait_name}.{action} on {reference}"))),
        }
    }

    fn diagnostic(&self) -> Result<Value> {
        let s = self.session.borrow();
        Ok(json!({
            "host": self.host,
            "remotes": remotes::load().iter().map(|r| json!({"name": r.name, "buttons": r.buttons.len()})).collect::<Vec<_>>(),
            "learning": Learning::load().map(|l| l.step),
            "session": s.as_ref().map(|s| json!({"devtype": format!("0x{:04x}", s.devtype), "model": s.model, "family": format!("{:?}", s.family), "mac": mac_text(&s.mac)})),
        }))
    }

    fn close(&self) {
        if let Some(s) = self.session.borrow_mut().take() {
            host::unsubscribe(s.subscription);
        }
    }

    /// From the answer to the hello Breezone sent (`discovery.udp`).
    fn identify(_host: &str, announced: Option<&Value>) -> Option<Found> {
        let reply = announced?.get("udp")?.get("reply")?.as_str()?;
        let h = parse_hello(&unhex(reply)?)?;
        let mac = mac_text(&h.mac);
        let note = (!h.name.is_empty()).then(|| format!("« {} »", h.name));
        Some(match model(h.devtype) {
            Some((_, m)) if h.locked => Found {
                model: format!("Broadlink {m}"),
                note: Some("verrouillé : désactivez « Verrouiller l'appareil » dans l'application Broadlink".into()),
                device_id: Some(mac.clone()),
                mac: Some(mac),
                unsupported: true,
                ..Found::default()
            },
            Some((_, m)) => Found { model: format!("Broadlink {m}"), note, device_id: Some(mac.clone()), mac: Some(mac), ..Found::default() },
            None => Found { model: format!("Broadlink 0x{:04x}", h.devtype), note, device_id: Some(mac.clone()), mac: Some(mac), unsupported: true, ..Found::default() },
        })
    }
}

module!(Broadlink);
