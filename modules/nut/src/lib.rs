//! NUT (Network UPS Tools): the UPS a NUT server watches (a NAS, a Raspberry Pi, a computer the
//! UPS is plugged into by USB), read on its text protocol (TCP, port 3493).
//!
//!   LIST UPS                → BEGIN LIST UPS / UPS <name> "<description>" / END LIST UPS
//!   LIST VAR <ups>          → BEGIN LIST VAR <ups> / VAR <ups> <variable> "<value>" / END …
//!   LIST CMD <ups>          → BEGIN LIST CMD <ups> / CMD <ups> <command> / END …
//!   USERNAME u / PASSWORD p → OK (checked at the first command that needs them)
//!   INSTCMD <ups> <command> → OK | ERR ACCESS-DENIED | ERR CMD-NOT-SUPPORTED …
//!   LOGOUT                  → OK Goodbye, and the server closes the connection
//!
//! Each question is one connection: the commands written at once, then `LOGOUT`, the answer read
//! until the server closes. Reading needs no user; the commands of the UPS (the beeper, a test of
//! the battery, an outlet) need a user of the server allowed to send them (`instcmds` in its
//! `upsd.users`).
//!
//! Each UPS is a battery (its charge, charging or discharging) with the power it supplies, and
//! measures the automations read: its runtime, its load, whether it is on battery (a power cut)
//! and whether its battery is to be replaced.

use breezone_module_sdk::{device, host, json, module, Described, DeviceInfo, Driver, Error, Found, Map, ReadUntil, Result, State, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;

pub const PORT: u16 = 3493;
const TIMEOUT_MS: u32 = 5_000;

pub const RUNTIME: &str = "runtime";
pub const LOAD: &str = "load";
pub const ON_BATTERY: &str = "on_battery";
pub const REPLACE: &str = "replace_battery";
pub const BEEPER: &str = "beeper_mute";
pub const TEST: &str = "battery_test";

/// The reference of a device of a UPS: the UPS itself, or one of its measures, buttons, outlets.
pub fn reference(ups: &str, what: &str) -> String {
    if what.is_empty() {
        ups.to_string()
    } else {
        format!("{ups}#{what}")
    }
}

/// The words of a line: separated by spaces, a quoted one may hold spaces, `\"` and `\\`.
pub fn words(line: &str) -> Vec<String> {
    let mut out = vec![];
    let mut chars = line.chars().peekable();
    loop {
        while chars.peek().is_some_and(|c| c.is_whitespace()) {
            chars.next();
        }
        let Some(&first) = chars.peek() else { break };
        let mut w = String::new();
        if first == '"' {
            chars.next();
            while let Some(c) = chars.next() {
                match c {
                    '\\' => w.extend(chars.next()),
                    '"' => break,
                    c => w.push(c),
                }
            }
        } else {
            while let Some(c) = chars.next_if(|c| !c.is_whitespace()) {
                w.push(c);
            }
        }
        out.push(w);
    }
    out
}

/// A word written for the server: quoted, its quotes and backslashes escaped.
pub fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The answer to one command.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    /// `BEGIN LIST <what>` … `END LIST <what>`: its lines, split in words.
    List(String, Vec<Vec<String>>),
    Ok,
    /// `ERR <code>`.
    Err(String),
}

/// The answers of a connection, in the order of its commands (the `LOGOUT` one left out).
pub fn replies(text: &str) -> Vec<Reply> {
    let mut out = vec![];
    let mut list: Option<(String, Vec<Vec<String>>)> = None;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some((what, lines)) = list.as_mut() {
            if line.strip_prefix("END LIST ").is_some_and(|w| w == what) {
                out.extend(list.take().map(|(w, l)| Reply::List(w, l)));
            } else {
                lines.push(words(line));
            }
        } else if let Some(what) = line.strip_prefix("BEGIN LIST ") {
            list = Some((what.to_string(), vec![]));
        } else if let Some(code) = line.strip_prefix("ERR ") {
            out.push(Reply::Err(code.split_whitespace().next().unwrap_or(code).to_string()));
        } else if line == "OK" || line.starts_with("OK TRACKING") {
            out.push(Reply::Ok);
        }
    }
    out
}

/// What a refusal of the server means.
pub fn refusal(code: &str) -> Error {
    match code {
        "ACCESS-DENIED" => Error::Invalid("the NUT server refuses: check its user and password, its right to send commands (instcmds), and that it accepts this address".into()),
        "USERNAME-REQUIRED" | "PASSWORD-REQUIRED" => Error::Invalid("the NUT server wants a user and a password".into()),
        "INVALID-USERNAME" | "INVALID-PASSWORD" => Error::Invalid("the NUT server refuses this user or password".into()),
        "UNKNOWN-UPS" => Error::Invalid("the NUT server has no UPS of this name".into()),
        "CMD-NOT-SUPPORTED" | "INVALID-ARGUMENT" => Error::Unsupported("this UPS does not take this command".into()),
        c => Error::Unreachable(format!("the NUT server answers {c}")),
    }
}

/// What the main device of a UPS is made of, fixed at the description: its state then holds the
/// fields these traits require, or is left out of a reading that lacks them.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Shape {
    /// Its charge is known: a battery.
    pub battery: bool,
    /// The power it supplies is known.
    pub power: bool,
}

/// A UPS as the server lists it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ups {
    pub name: String,
    pub description: String,
    /// Its variables (`battery.charge`, `ups.status`…).
    pub vars: BTreeMap<String, String>,
    /// The commands it takes (`beeper.mute`, `test.battery.start.quick`…).
    pub commands: Vec<String>,
    /// Why it cannot be read now (`DATA-STALE`, `DRIVER-NOT-CONNECTED`): its devices are
    /// unavailable.
    pub missing: Option<String>,
}

impl Ups {
    fn var(&self, k: &str) -> Option<&str> {
        self.vars.get(k).map(String::as_str).filter(|v| !v.is_empty())
    }

    fn num(&self, k: &str) -> Option<f64> {
        self.var(k)?.trim().parse().ok().filter(|v: &f64| v.is_finite())
    }

    /// The flags of `ups.status` (`OL`, `OB`, `LB`, `CHRG`, `RB`…).
    pub fn flags(&self) -> Vec<&str> {
        self.var("ups.status").map(|s| s.split_whitespace().collect()).unwrap_or_default()
    }

    fn has(&self, flag: &str) -> bool {
        self.flags().contains(&flag)
    }

    /// Its name for the user: its description, else its make and model, else its name on the
    /// server.
    pub fn label(&self) -> String {
        let d = self.description.trim();
        if !d.is_empty() && !d.eq_ignore_ascii_case("unavailable") && !d.eq_ignore_ascii_case("description unavailable") {
            return d.to_string();
        }
        let mfr = self.var("device.mfr").or(self.var("ups.mfr")).unwrap_or_default().trim();
        let model = self.var("device.model").or(self.var("ups.model")).unwrap_or_default().trim();
        match (mfr, model) {
            ("", "") => format!("Onduleur {}", self.name),
            (m, "") | ("", m) => m.to_string(),
            (m, model) if model.to_lowercase().starts_with(&m.to_lowercase()) => model.to_string(),
            (m, model) => format!("{m} {model}"),
        }
    }

    /// The power it supplies (W): measured, else its load of its rated power.
    pub fn power(&self) -> Option<f64> {
        self.num("ups.realpower").or_else(|| Some(self.num("ups.load")? * self.num("ups.realpower.nominal")? / 100.0))
    }

    /// What its main device is made of, from what it says now.
    pub fn shape(&self) -> Shape {
        Shape { battery: self.num("battery.charge").is_some(), power: self.power().is_some() }
    }

    /// Whether an outlet is on, when it says.
    fn outlet_on(&self, n: u32) -> Option<bool> {
        self.var(&format!("outlet.{n}.status")).map(|s| s.eq_ignore_ascii_case("on"))
    }

    /// The test of the battery it takes: the quick one when it has it.
    fn test_command(&self) -> Option<&str> {
        ["test.battery.start.quick", "test.battery.start"].into_iter().find(|c| self.commands.iter().any(|x| x == c))
    }

    fn takes(&self, c: &str) -> bool {
        self.commands.iter().any(|x| x == c)
    }

    /// The outlets it can switch and whose state it says: (number, name).
    pub fn outlets(&self) -> Vec<(u32, String)> {
        let mut out: Vec<(u32, String)> = self
            .vars
            .iter()
            .filter_map(|(k, v)| {
                let n: u32 = k.strip_prefix("outlet.")?.strip_suffix(".switchable")?.parse().ok()?;
                let on = format!("outlet.{n}.load.on");
                let off = format!("outlet.{n}.load.off");
                (n > 0 && v == "yes" && self.takes(&on) && self.takes(&off) && self.outlet_on(n).is_some())
                    .then(|| (n, self.var(&format!("outlet.{n}.desc")).map(str::to_string).unwrap_or_else(|| format!("Prise {n}"))))
            })
            .collect();
        out.sort();
        out
    }

    /// Its devices: the buttons and the outlets only when a user may send commands.
    pub fn devices(&self, commands: bool) -> Vec<DeviceInfo> {
        let base = self.label();
        let mut out = vec![];
        match self.shape() {
            Shape { battery: true, power: true } => out.push(device(self.name.clone(), "battery", &["energy.battery@1", "energy.power@1"], base.clone())),
            Shape { battery: true, power: false } => out.push(device(self.name.clone(), "battery", &["energy.battery@1"], base.clone())),
            Shape { battery: false, power: true } => out.push(device(self.name.clone(), "energy.power", &["energy.power@1"], base.clone())),
            Shape { battery: false, power: false } => {}
        }
        let sensor = |what: &str, name: &str| device(reference(&self.name, what), "sensor", &["generic.sensor@1"], format!("{base} – {name}"));
        if self.num("battery.runtime").is_some() {
            out.push(sensor(RUNTIME, "autonomie"));
        }
        if self.num("ups.load").is_some() {
            out.push(sensor(LOAD, "charge de sortie"));
        }
        out.push(sensor(ON_BATTERY, "sur batterie"));
        out.push(sensor(REPLACE, "batterie à remplacer"));
        if commands {
            let button = |what: &str, name: &str| device(reference(&self.name, what), "other", &["generic.button@1"], format!("{base} – {name}"));
            if self.takes("beeper.mute") {
                out.push(button(BEEPER, "couper le bip"));
            }
            if self.test_command().is_some() {
                out.push(button(TEST, "tester la batterie"));
            }
            for (n, name) in self.outlets() {
                out.push(device(reference(&self.name, &format!("outlet{n}")), "switch", &["switch.relay@1"], format!("{base} – {name}")));
            }
        }
        out
    }

    /// The state of each of its devices, its main one made as `shape` (the description) says;
    /// none when it cannot be read now.
    pub fn states(&self, commands: bool, shape: Shape) -> Vec<(String, State)> {
        if self.missing.is_some() {
            return vec![];
        }
        let round1 = |v: f64| (v * 10.0).round() / 10.0;
        let mut out = vec![];
        let soc = self.num("battery.charge");
        let power = self.power();
        // A field its traits require that this reading lacks: its main device is not read now.
        if (shape.battery || shape.power) && (soc.is_some() || !shape.battery) && (power.is_some() || !shape.power) {
            let mut main = Map::new();
            if let Some(c) = soc.filter(|_| shape.battery) {
                main.insert("soc".into(), json!(c.round().clamp(0.0, 100.0) as i64));
                let status = if self.has("CHRG") {
                    "charging"
                } else if self.has("OB") || self.has("DISCHRG") {
                    "discharging"
                } else {
                    "idle"
                };
                main.insert("status".into(), json!(status));
            }
            if let Some(p) = power.filter(|_| shape.power) {
                main.insert("power".into(), json!(round1(p.max(0.0))));
                // The voltage of what it supplies: the mains it takes falls to 0 in a power cut.
                if let Some(v) = self.num("output.voltage").or_else(|| self.num("input.voltage")) {
                    main.insert("voltage".into(), json!(round1(v)));
                }
                if let Some(a) = self.num("output.current") {
                    main.insert("current".into(), json!(round1(a)));
                }
            }
            out.push((self.name.clone(), main));
        }
        let value = |v: Option<f64>, unit: &str| {
            let mut s = Map::new();
            s.insert("value".into(), v.map_or(Value::Null, |v| json!(round1(v))));
            s.insert("unit".into(), json!(unit));
            s
        };
        let yes_no = |b: bool| {
            let mut s = Map::new();
            s.insert("code".into(), json!(if b { "yes" } else { "no" }));
            s
        };
        if let Some(r) = self.num("battery.runtime") {
            out.push((reference(&self.name, RUNTIME), value(Some(r / 60.0), "min")));
        }
        if let Some(l) = self.num("ups.load") {
            out.push((reference(&self.name, LOAD), value(Some(l), "%")));
        }
        out.push((reference(&self.name, ON_BATTERY), yes_no(self.has("OB"))));
        out.push((reference(&self.name, REPLACE), yes_no(self.has("RB"))));
        if commands {
            for (n, _) in self.outlets() {
                let mut s = Map::new();
                s.insert("on".into(), json!(self.outlet_on(n) == Some(true)));
                out.push((reference(&self.name, &format!("outlet{n}")), s));
            }
        }
        out
    }
}

/// `tcp://host:port`, the port 3493 unless given; an IPv6 address between brackets.
pub fn address(host_: &str) -> String {
    let h = host_.trim().trim_start_matches("tcp://").trim_end_matches('/');
    let port = |p: &str| p.parse::<u16>().is_ok();
    let has_port = if h.starts_with('[') {
        h.rsplit_once("]:").is_some_and(|(_, p)| port(p))
    } else if h.matches(':').count() > 1 {
        return format!("tcp://[{h}]:{PORT}");
    } else {
        h.rsplit_once(':').is_some_and(|(_, p)| port(p))
    };
    if has_port {
        format!("tcp://{h}")
    } else {
        format!("tcp://{h}:{PORT}")
    }
}

/// One connection: the commands, then `LOGOUT`; the answers, in order.
pub fn ask(addr: &str, commands: &[String]) -> Result<Vec<Reply>> {
    let mut text: String = commands.iter().map(|c| format!("{c}\n")).collect();
    text.push_str("LOGOUT\n");
    let answer = host::exchange(addr, text.as_bytes(), ReadUntil::Close, TIMEOUT_MS)?;
    Ok(replies(&String::from_utf8_lossy(&answer)))
}

/// The UPS a server lists: (name, description).
pub fn list_ups(addr: &str) -> Result<Vec<(String, String)>> {
    let replies = ask(addr, &["LIST UPS".into()])?;
    if let Some(lines) = replies.iter().find_map(|r| match r {
        Reply::List(what, lines) if what == "UPS" => Some(lines),
        _ => None,
    }) {
        return Ok(lines.iter().filter(|w| w.len() >= 2 && w[0] == "UPS").map(|w| (w[1].clone(), w.get(2).cloned().unwrap_or_default())).collect());
    }
    match replies.into_iter().next() {
        Some(Reply::Err(code)) => Err(refusal(&code)),
        _ => Err(Error::Unreachable("this is not a NUT server".into())),
    }
}

/// The variables (and the commands, when `commands`) of these UPS, in one connection. A list is
/// known by its header; a refusal, by the command it answers.
pub fn read_ups(addr: &str, list: &[(String, String)], commands: bool) -> Result<Vec<Ups>> {
    let mut asked: Vec<(String, String)> = vec![];
    for (name, _) in list {
        asked.push((name.clone(), format!("LIST VAR {name}")));
        if commands {
            asked.push((name.clone(), format!("LIST CMD {name}")));
        }
    }
    let replies = ask(addr, &asked.iter().map(|(_, c)| c.clone()).collect::<Vec<_>>())?;
    let mut lists: BTreeMap<String, Vec<Vec<String>>> = BTreeMap::new();
    let mut refused: BTreeMap<String, String> = BTreeMap::new();
    for (i, r) in replies.into_iter().enumerate() {
        match r {
            Reply::List(what, lines) => {
                lists.insert(what, lines);
            }
            Reply::Err(code) if code == "ACCESS-DENIED" => return Err(refusal(&code)),
            Reply::Err(code) => {
                if let Some((name, _)) = asked.get(i) {
                    refused.entry(name.clone()).or_insert(code);
                }
            }
            Reply::Ok => {}
        }
    }
    Ok(list
        .iter()
        .map(|(name, description)| {
            let vars = lists.remove(&format!("VAR {name}"));
            let cmds = lists.remove(&format!("CMD {name}")).unwrap_or_default();
            Ups {
                name: name.clone(),
                description: description.clone(),
                missing: vars.is_none().then(|| refused.remove(name).unwrap_or_else(|| "NO-ANSWER".into())),
                vars: vars.unwrap_or_default().into_iter().filter(|w| w.len() >= 4 && w[0] == "VAR").map(|w| (w[2].clone(), w[3].clone())).collect(),
                commands: cmds.into_iter().filter(|w| w.len() >= 3 && w[0] == "CMD").map(|w| w[2].clone()).collect(),
            }
        })
        .collect())
}

pub struct Nut {
    addr: String,
    /// The one UPS of the server to show, when given.
    only: Option<String>,
    /// The user that sends the commands: (name, password).
    user: Option<(String, String)>,
    /// The UPS of the server and their commands, each as last read well.
    known: RefCell<Vec<Ups>>,
    /// What the main device of each UPS was described as.
    shapes: RefCell<BTreeMap<String, Shape>>,
}

impl Nut {
    fn commands(&self) -> bool {
        self.user.is_some()
    }

    /// The UPS to show, listed again from the server.
    fn listed(&self) -> Result<Vec<(String, String)>> {
        let all = list_ups(&self.addr)?;
        match &self.only {
            // upsd finds a UPS whatever its case: its name kept as the server lists it.
            Some(name) => all.into_iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|u| vec![u]).ok_or_else(|| refusal("UNKNOWN-UPS")),
            None => Ok(all),
        }
    }

    /// The UPS now, listed again at each reading so that one added to the server is read (and its
    /// devices described); their commands asked at the description or for a new UPS only.
    fn load(&self, describe: bool) -> Result<Vec<Ups>> {
        let known = self.known.borrow().clone();
        let list = self.listed()?;
        let new = list.iter().any(|(n, _)| !known.iter().any(|k| &k.name == n));
        let commands = self.commands() && (describe || new);
        let mut ups = read_ups(&self.addr, &list, commands)?;
        if !commands {
            for u in &mut ups {
                u.commands = known.iter().find(|k| k.name == u.name).map(|k| k.commands.clone()).unwrap_or_default();
            }
        }
        // One that cannot be read now keeps its last good reading; one the server no longer knows
        // goes.
        let next = ups
            .iter()
            .filter(|u| u.missing.as_deref() != Some("UNKNOWN-UPS"))
            .map(|u| match (&u.missing, known.iter().find(|k| k.name == u.name)) {
                (Some(_), Some(k)) => k.clone(),
                _ => u.clone(),
            })
            .collect();
        *self.known.borrow_mut() = next;
        Ok(ups)
    }

    /// A UPS as last read well.
    fn known(&self, name: &str) -> Option<Ups> {
        self.known.borrow().iter().find(|u| u.name == name).cloned()
    }

    fn send(&self, ups: &str, command: &str) -> Result<()> {
        let (user, password) = self.user.as_ref().ok_or_else(|| Error::Invalid("a user of the NUT server is needed to send commands".into()))?;
        let asked = [format!("USERNAME {}", quoted(user)), format!("PASSWORD {}", quoted(password)), format!("INSTCMD {ups} {command}")];
        let replies = ask(&self.addr, &asked)?;
        if let Some(Reply::Err(code)) = replies.iter().find(|r| matches!(r, Reply::Err(_))) {
            return Err(refusal(code));
        }
        if replies.len() < asked.len() {
            return Err(Error::Unreachable("the NUT server did not answer the command".into()));
        }
        Ok(())
    }
}

/// A text of the configuration, trimmed; none when empty.
fn word(v: &Value, k: &str) -> Option<String> {
    v[k].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

impl Driver for Nut {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host_ = word(&config, "host").ok_or_else(|| Error::Invalid("the address of the NUT server is required".into()))?;
        if host_.chars().any(|c| c.is_whitespace() || c == '/' && !host_.starts_with("tcp://")) {
            return Err(Error::Invalid("the address is a name or an IP address, with its port if not 3493".into()));
        }
        let only = word(&config, "ups");
        if only.as_deref().is_some_and(|u| u.chars().any(|c| c.is_whitespace() || c == '"')) {
            return Err(Error::Invalid("the name of a UPS has no spaces".into()));
        }
        let password = secret.as_ref().and_then(|s| s["password"].as_str()).filter(|p| !p.is_empty()).map(str::to_string);
        let user = match (word(&config, "username"), password) {
            (Some(u), Some(p)) => Some((u, p)),
            (None, None) => None,
            (Some(_), None) => return Err(Error::Invalid("the password of the user is required".into())),
            (None, Some(_)) => return Err(Error::Invalid("the user of the password is required".into())),
        };
        if user.as_ref().is_some_and(|(u, p)| u.contains(['\n', '\r']) || p.contains(['\n', '\r'])) {
            return Err(Error::Invalid("the user and the password are on one line".into()));
        }
        Ok(Nut { addr: address(&host_), only, user, known: RefCell::default(), shapes: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let ups = self.load(true)?;
        let model = match ups.as_slice() {
            [one] => one.label(),
            _ => "Serveur NUT".into(),
        };
        let firmware = match ups.as_slice() {
            [one] => one.var("ups.firmware").map(str::to_string),
            _ => None,
        };
        // One that cannot be read now is described as it was last read well; not at all when it never was:
        // its devices come at the first reading that has them.
        let described: Vec<Ups> = ups.iter().filter_map(|u| if u.missing.is_none() { Some(u.clone()) } else { self.known(&u.name).filter(|k| k.missing.is_none()) }).collect();
        *self.shapes.borrow_mut() = described.iter().map(|u| (u.name.clone(), u.shape())).collect();
        Ok(Described { model, firmware, devices: described.iter().flat_map(|u| u.devices(self.commands())).collect(), identity: None })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let ups = self.load(false)?;
        let shapes = self.shapes.borrow();
        // A UPS not described yet is read as it is now: its references, unknown, have it described.
        Ok(ups.iter().flat_map(|u| u.states(self.commands(), shapes.get(&u.name).copied().unwrap_or_else(|| u.shape()))).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let (name, what) = reference.split_once('#').ok_or_else(|| Error::Unsupported(format!("{reference}: nothing to drive")))?;
        let ups = match self.known(name) {
            Some(u) => u,
            None => {
                self.load(false)?;
                self.known(name).ok_or_else(|| Error::Invalid(format!("{name}: unknown UPS")))?
            }
        };
        let command = match (what, trait_name, action) {
            (BEEPER, "generic.button", "press") => "beeper.mute".to_string(),
            (TEST, "generic.button", "press") => ups.test_command().ok_or_else(|| refusal("CMD-NOT-SUPPORTED"))?.to_string(),
            (o, "switch.relay", "set") if o.starts_with("outlet") => {
                let n: u32 = o["outlet".len()..].parse().map_err(|_| Error::Invalid(format!("{reference}: unknown outlet")))?;
                let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("`on` expected".into()))?;
                format!("outlet.{n}.load.{}", if on { "on" } else { "off" })
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        };
        self.send(name, &command)
    }

    /// Each UPS with its status and what it says of itself (no user nor password).
    fn diagnostic(&self) -> Result<Value> {
        let ups = self.load(true)?;
        Ok(json!({
            "commands": self.commands(),
            "ups": ups.iter().map(|u| json!({
                "name": u.name,
                "missing": u.missing,
                "status": u.var("ups.status"),
                "vars": u.vars,
                "commands": u.commands,
            })).collect::<Vec<_>>(),
        }))
    }

    /// A NUT server: the UPS it lists, the first one's make and serial number.
    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let addr = address(host_);
        let list = list_ups(&addr).ok()?;
        let first = read_ups(&addr, &list[..list.len().min(1)], false).ok().and_then(|u| u.into_iter().next());
        let model = match (&first, list.as_slice()) {
            (Some(u), [_]) => u.label(),
            (None, [(name, description)]) => Ups { name: name.clone(), description: description.clone(), ..Ups::default() }.label(),
            (_, all) => format!("Serveur NUT ({} onduleurs)", all.len()),
        };
        let serial = first.as_ref().and_then(|u| u.var("device.serial").or(u.var("ups.serial")).map(|s| s.trim().to_string())).filter(|s| !s.is_empty());
        Some(Found {
            model,
            note: Some("un utilisateur du serveur NUT est utile pour le bip, le test de la batterie et les prises pilotables".into()),
            device_id: serial,
            firmware: first.as_ref().and_then(|u| u.var("ups.firmware").map(str::to_string)),
            unsupported: list.is_empty(),
            ..Found::default()
        })
    }
}

module!(Nut);

#[cfg(test)]
mod tests;
