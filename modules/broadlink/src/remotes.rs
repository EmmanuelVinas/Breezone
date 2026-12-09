//! The devices an RM drives by codes (a TV, a fan…), each with its buttons, kept in the store of
//! the source: `remotes` lists them (`[{"id", "name"}]`), `remote:<id>` holds the buttons of one
//! (`[{"name", "codes": [base64…]}]`). The codes of the form are merged into them once, each time
//! that text changes; a learning in progress is kept under `learning`.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use breezone_module_sdk::{host, json, Error, Result, Value};

/// Names of devices and buttons, at most.
pub const MAX_NAME: usize = 40;
/// Buttons of all the devices, at most.
pub const MAX_BUTTONS: usize = 200;
/// The store keeps 64 KiB a key: the buttons of one device stay under it.
const MAX_STORED: usize = 60 << 10;

#[derive(Debug, Clone, PartialEq)]
pub struct Button {
    pub name: String,
    /// One code, or those of a toggle sent in turn.
    pub packets: Vec<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Remote {
    pub id: String,
    pub name: String,
    pub buttons: Vec<Button>,
}

impl Remote {
    pub fn reference(&self) -> String {
        format!("remote:{}", self.id)
    }

    pub fn button(&self, name: &str) -> Option<&Button> {
        self.buttons.iter().find(|b| b.name == name)
    }
}

fn get(key: &str) -> Option<Value> {
    host::store_get(key).and_then(|b| breezone_module_sdk::serde_json::from_slice(&b).ok())
}

fn put(key: &str, v: Option<&Value>) {
    host::store_set(key, v.map(|v| v.to_string().into_bytes()).as_deref());
}

/// A name given by the user, trimmed, or why it is refused.
pub fn name(text: Option<&Value>, what: &str) -> Result<String> {
    let n = text.and_then(Value::as_str).map(str::trim).unwrap_or_default();
    if n.is_empty() || n.chars().count() > MAX_NAME {
        return Err(Error::Invalid(format!("{what}: 1 to {MAX_NAME} characters")));
    }
    Ok(n.to_string())
}

/// Every device and its buttons, from the store.
pub fn load() -> Vec<Remote> {
    let index = get("remotes").and_then(|v| v.as_array().cloned()).unwrap_or_default();
    index
        .iter()
        .filter_map(|r| {
            let id = r["id"].as_str()?.to_string();
            let name = r["name"].as_str()?.to_string();
            let buttons = get(&format!("remote:{id}"))
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default()
                .iter()
                .filter_map(|b| {
                    let packets: Vec<Vec<u8>> = b["codes"].as_array()?.iter().filter_map(|c| STANDARD.decode(c.as_str()?).ok()).collect();
                    Some(Button { name: b["name"].as_str()?.to_string(), packets }).filter(|b| !b.packets.is_empty())
                })
                .collect();
            Some(Remote { id, name, buttons })
        })
        .collect()
}

/// Keeps one device (its buttons), or says it is too large.
pub fn save(r: &Remote) -> Result<()> {
    let buttons: Vec<Value> = r.buttons.iter().map(|b| json!({"name": b.name, "codes": b.packets.iter().map(|p| STANDARD.encode(p)).collect::<Vec<_>>()})).collect();
    let v = Value::Array(buttons);
    if v.to_string().len() > MAX_STORED {
        return Err(Error::Invalid(format!("too many codes for {}: make another device", r.name)));
    }
    put(&format!("remote:{}", r.id), Some(&v));
    Ok(())
}

/// Keeps the list of the devices (their buttons are kept apart, by [save]).
pub fn save_index(all: &[Remote]) {
    let v = Value::Array(all.iter().map(|r| json!({"id": r.id, "name": r.name})).collect());
    put("remotes", Some(&v));
}

pub fn forget(r: &Remote) {
    put(&format!("remote:{}", r.id), None);
    host::store_set(&format!("next:{}", r.id), None);
}

/// The device of this name, made if need be (kept by the caller).
pub fn named<'a>(all: &'a mut Vec<Remote>, name: &str) -> &'a mut Remote {
    let at = match all.iter().position(|r| r.name.to_lowercase() == name.to_lowercase()) {
        Some(i) => i,
        None => {
            let next = all.iter().filter_map(|r| r.id.strip_prefix('r')?.parse::<u32>().ok()).max().unwrap_or(0) + 1;
            all.push(Remote { id: format!("r{next}"), name: name.to_string(), buttons: vec![] });
            all.len() - 1
        }
    };
    &mut all[at]
}

pub fn count(all: &[Remote]) -> usize {
    all.iter().map(|r| r.buttons.len()).sum()
}

/// A code of the form: the device it belongs to, the name of its button, its codes.
pub type Imported = (String, String, Vec<Vec<u8>>);

fn fingerprint(text: &str) -> String {
    let h = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    format!("{h:016x}")
}

/// Merges the codes of the form into the devices, once for each text of the form: a button of the
/// same name takes the imported codes, the others are kept.
pub fn import(text: &str, codes: &[Imported]) -> Result<()> {
    if codes.is_empty() {
        return Ok(());
    }
    let mark = fingerprint(text);
    if host::store_get("imported").is_some_and(|m| m == mark.as_bytes()) {
        return Ok(());
    }
    let mut all = load();
    for (device, command, packets) in codes {
        let r = named(&mut all, device);
        match r.buttons.iter_mut().find(|b| &b.name == command) {
            Some(b) => b.packets = packets.clone(),
            None => r.buttons.push(Button { name: command.clone(), packets: packets.clone() }),
        }
    }
    while count(&all) > MAX_BUTTONS {
        let Some(r) = all.iter_mut().rev().find(|r| !r.buttons.is_empty()) else { break };
        r.buttons.pop();
    }
    for r in &all {
        save(r)?;
    }
    save_index(&all);
    host::store_set("imported", Some(mark.as_bytes()));
    Ok(())
}

/// The next code of a button (a toggle sends each one in turn), remembered in the store.
pub fn next_packet(r: &Remote, b: &Button) -> Vec<u8> {
    let key = format!("next:{}/{}", r.id, b.name);
    let at = host::store_get(&key).and_then(|v| String::from_utf8(v).ok()).and_then(|t| t.parse::<usize>().ok()).unwrap_or(0) % b.packets.len();
    if b.packets.len() > 1 {
        host::store_set(&key, Some((at + 1).to_string().as_bytes()));
    }
    b.packets[at].clone()
}

/// Where a learning is: what the user is asked to do, for which button, since when.
#[derive(Debug, Clone, PartialEq)]
pub struct Learning {
    /// `listening`, `sweeping`, `press`, `received` or `failed` (the values of `remote.learner`).
    pub step: String,
    pub remote: String,
    pub button: String,
    pub radio: bool,
    pub toggle: bool,
    /// When the current step began (seconds).
    pub since: i64,
    /// The frequency found (RF), as the device told it.
    pub frequency: Vec<u8>,
    /// The code received.
    pub code: Vec<u8>,
}

impl Learning {
    pub fn load() -> Option<Learning> {
        let v = get("learning")?;
        let bytes = |k: &str| v[k].as_str().and_then(|c| STANDARD.decode(c).ok()).unwrap_or_default();
        Some(Learning {
            step: v["step"].as_str()?.to_string(),
            remote: v["remote"].as_str()?.to_string(),
            button: v["button"].as_str()?.to_string(),
            radio: v["radio"].as_bool().unwrap_or(false),
            toggle: v["toggle"].as_bool().unwrap_or(false),
            since: v["since"].as_i64().unwrap_or(0),
            frequency: bytes("frequency"),
            code: bytes("code"),
        })
    }

    pub fn save(&self) {
        put(
            "learning",
            Some(&json!({
                "step": self.step, "remote": self.remote, "button": self.button, "radio": self.radio, "toggle": self.toggle,
                "since": self.since, "frequency": STANDARD.encode(&self.frequency), "code": STANDARD.encode(&self.code),
            })),
        );
    }

    pub fn clear() {
        put("learning", None);
    }

    /// Still waiting for the user (a code, a frequency).
    pub fn waiting(&self) -> bool {
        matches!(self.step.as_str(), "listening" | "sweeping" | "press")
    }

    pub fn go(&mut self, step: &str) {
        self.step = step.to_string();
        self.since = host::now();
        self.save();
    }
}
