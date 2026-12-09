//! Hoben pellet stoves (Inovalp), and those built on them such as the Fondis Modbox Granulés,
//! through the MyHoben service: the stove keeps a connection to `myhoben.fr`, which relays the
//! Modbus frames of its clients. Each reading opens a connection, reads the 20 registers of the
//! stove and closes it, as the app does when it refreshes.
//!
//! Only the stoves of the profile the app calls V4 are read (their registers are known); a setpoint
//! is changed as the app's override (a temperature for a while). Switching the stove on or off is
//! not offered yet: its encoding on these stoves is not known.

mod protocol;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Result, State, Value};
use protocol::{Answer, Message, Opened, V4};
use std::cell::RefCell;

/// How long an answer of the service may take.
const TIMEOUT_MS: u32 = 8000;
/// The override of a setpoint changed here, by default (minutes; the app goes up to a day).
const OVERRIDE_MINUTES: u16 = 180;
/// The setpoints the app offers.
const SETPOINT_MIN: f64 = 5.0;
const SETPOINT_MAX: f64 = 30.0;
/// Where the client's id the service gave is kept.
const DEVICE_KEY: &str = "device";

const STOVE: &str = "stove";
const STATE: &str = "state";
const POWER: &str = "power";
const SMOKE: &str = "smoke";
const FAULT: &str = "fault";
const MODE: &str = "mode";
const VENTILATION: &str = "ventilation";

fn unreachable(e: Error) -> Error {
    match e {
        Error::Unreachable(m) if m.contains("timeout") || m.contains("in time") => Error::Unreachable("MyHoben ne répond pas".into()),
        Error::Unreachable(m) if m.contains("closed") => Error::Unreachable("MyHoben a fermé la connexion".into()),
        Error::Unreachable(m) => Error::Unreachable(format!("MyHoben : {m}")),
        other => other,
    }
}

/// A connection to the service, opened for one call.
struct Session {
    subscription: u32,
    buf: Vec<u8>,
}

impl Drop for Session {
    fn drop(&mut self) {
        host::unsubscribe(self.subscription);
    }
}

impl Session {
    /// Opens the connection and the stove's session: `code` answers the service if it wants the
    /// client authorised.
    fn open(user: &str, code: Option<u16>) -> Result<(Session, Opened)> {
        let subscription = host::subscribe(protocol::SERVER).map_err(unreachable)?;
        let mut session = Session { subscription, buf: vec![] };
        let device = protocol::device_guid(host::store_get(DEVICE_KEY).as_deref());
        session.send(&protocol::open_client(user, &device))?;
        let mut code_sent = false;
        loop {
            match session.next()? {
                Message::Ping => session.send(&[protocol::PONG])?,
                Message::Opened(opened) => {
                    if opened.device != device && opened.device.bytes().any(|b| b != b'0') {
                        host::store_set(DEVICE_KEY, Some(opened.device.as_bytes()));
                    }
                    return Ok((session, opened));
                }
                Message::AuthRequired => match code {
                    Some(code) if !code_sent => {
                        session.send(&protocol::device_auth(code))?;
                        code_sent = true;
                    }
                    Some(_) => return Err(Error::Invalid("MyHoben redemande un code d'autorisation : celui saisi n'est plus valable".into())),
                    None => return Err(Error::Invalid("MyHoben demande un code d'autorisation pour Breezone : saisissez-le dans les réglages du poêle, puis enregistrez".into())),
                },
                Message::Closed(reason) => return Err(Error::Invalid(protocol::closed_reason(reason))),
                Message::Data(_) => {}
            }
        }
    }

    fn send(&self, data: &[u8]) -> Result<()> {
        host::send(self.subscription, data).map_err(unreachable)
    }

    /// The next whole message of the service.
    fn next(&mut self) -> Result<Message> {
        loop {
            match protocol::next(&self.buf) {
                Ok(Some((message, len))) => {
                    self.buf.drain(..len);
                    return Ok(message);
                }
                Ok(None) => {}
                Err(kind) => return Err(Error::Invalid(format!("MyHoben a envoyé un message inconnu (type {kind})"))),
            }
            let piece = host::receive(self.subscription, TIMEOUT_MS).map_err(unreachable)?;
            if piece.is_empty() {
                return Err(Error::Unreachable("MyHoben a fermé la connexion".into()));
            }
            self.buf.extend_from_slice(&piece);
        }
    }

    /// Sends a Modbus frame and waits for the answer of its transaction.
    fn ask(&mut self, frame: &[u8], transaction: u16) -> Result<Answer> {
        self.send(frame)?;
        loop {
            match self.next()? {
                Message::Ping => self.send(&[protocol::PONG])?,
                Message::Data(answer) if answer.transaction == transaction => return Ok(answer),
                Message::Closed(reason) => return Err(Error::Invalid(protocol::closed_reason(reason))),
                _ => {}
            }
        }
    }

    fn read_v4(&mut self) -> Result<(Vec<u16>, V4)> {
        let answer = self.ask(&protocol::read_input(protocol::V4_START, protocol::V4_COUNT), protocol::READ_TRANSACTION)?;
        if let Some(code) = answer.exception() {
            return Err(Error::Invalid(format!("le poêle a refusé la lecture (exception Modbus {code})")));
        }
        let registers = answer.registers().ok_or_else(|| Error::Invalid("le poêle a répondu une lecture mal formée".into()))?;
        let state = V4::parse(&registers).ok_or_else(|| Error::Invalid(format!("le poêle a répondu {} registres au lieu de 20", registers.len())))?;
        Ok((registers, state))
    }

    /// Writes a register as a command of the app, refused if the stove answers an exception.
    fn write(&mut self, address: u16, value: u16) -> Result<()> {
        let answer = self.ask(&protocol::write_single(address, value), protocol::COMMAND_TRANSACTION)?;
        match answer.exception() {
            Some(code) => Err(Error::Invalid(format!("le poêle a refusé la commande (registre {address}, exception Modbus {code})"))),
            None => Ok(()),
        }
    }
}

/// The stoves this module reads.
fn supported(opened: &Opened) -> Result<()> {
    if opened.v4() {
        return Ok(());
    }
    Err(Error::Unsupported(format!(
        "ce poêle (type {}, révision {}, logiciel {}) n'est pas encore pris en charge : seuls les poêles du profil V4 de MyHoben le sont",
        opened.product_type,
        opened.revision,
        opened.firmware()
    )))
}

pub struct Stove {
    user: String,
    code: Option<u16>,
    override_minutes: u16,
    /// What the stove said of itself at the last opening.
    opened: RefCell<Option<Opened>>,
}

impl Stove {
    fn session(&self) -> Result<Session> {
        let (session, opened) = Session::open(&self.user, self.code)?;
        supported(&opened)?;
        *self.opened.borrow_mut() = Some(opened);
        Ok(session)
    }
}

fn sensor(value: Option<f64>, unit: &str) -> State {
    let mut s = State::new();
    s.insert("value".into(), value.map(Value::from).unwrap_or(Value::Null));
    s.insert("unit".into(), unit.into());
    s
}

fn text(text: String) -> State {
    let mut s = State::new();
    s.insert("text".into(), text.into());
    s
}

/// The state of each device from what the stove said.
pub(crate) fn states(v: &V4) -> Vec<(String, State)> {
    let on = v.on.unwrap_or_else(|| v.burning());
    let mut stove = State::new();
    stove.insert("on".into(), on.into());
    stove.insert("mode".into(), if on { "heating" } else { "stop" }.into());
    stove.insert("demand".into(), v.burning().into());
    if let Some(t) = v.room {
        stove.insert("room_temp".into(), t.into());
    }
    if let Some(t) = v.setpoint {
        stove.insert("setpoint".into(), t.into());
    }
    vec![
        (STOVE.into(), stove),
        (STATE.into(), text(v.state_label())),
        (POWER.into(), sensor(v.power.map(f64::from), "%")),
        (SMOKE.into(), sensor(v.smoke, "°C")),
        (FAULT.into(), text(v.fault_label())),
        (MODE.into(), text(v.mode_label())),
        (VENTILATION.into(), text(v.ventilation_label())),
    ]
}

impl Driver for Stove {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let field = |name: &str| secret.as_ref().and_then(|s| s.get(name)).or_else(|| config.get(name)).filter(|v| !v.is_null()).cloned();
        let identifier = field("identifier").and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
        let user = protocol::user_guid(&identifier).ok_or_else(|| Error::Invalid("l'identifiant MyHoben a 32 chiffres et lettres (de a à f), tirets en plus".into()))?;
        let code = match field("code") {
            None => None,
            Some(v) => Some(v.as_u64().and_then(|c| u16::try_from(c).ok()).ok_or_else(|| Error::Invalid("le code d'autorisation est un nombre de 0 à 65535".into()))?),
        };
        let override_minutes = match field("override_minutes").and_then(|v| v.as_u64()) {
            None => OVERRIDE_MINUTES,
            Some(m) if (15..=1440).contains(&m) => m as u16,
            Some(_) => return Err(Error::Invalid("la durée d'une consigne va de 15 à 1440 minutes".into())),
        };
        Ok(Stove { user, code, override_minutes, opened: RefCell::new(None) })
    }

    fn describe(&self) -> Result<Described> {
        drop(self.session()?);
        let firmware = self.opened.borrow().as_ref().map(Opened::firmware);
        let devices = vec![
            device(STOVE, "climate.zone", &["climate.zone@1"], "Poêle"),
            device(STATE, "generic.sensor", &["generic.sensor@1"], "État du poêle"),
            device(POWER, "generic.sensor", &["generic.sensor@1"], "Puissance du poêle"),
            device(SMOKE, "generic.sensor", &["generic.sensor@1"], "Température des fumées"),
            device(FAULT, "generic.sensor", &["generic.sensor@1"], "Défaut du poêle"),
            device(MODE, "generic.sensor", &["generic.sensor@1"], "Mode du poêle"),
            device(VENTILATION, "generic.sensor", &["generic.sensor@1"], "Ventilation du poêle"),
        ];
        Ok(Described { model: "Poêle à granulés Hoben".into(), firmware, devices, identity: None })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let (_, v) = self.session()?.read_v4()?;
        Ok(states(&v))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if reference != STOVE || trait_name != "climate.zone" || action != "set" {
            return Err(Error::Unsupported(format!("{reference} : rien à piloter")));
        }
        if params.contains_key("on") || params.get("mode").is_some_and(|m| m == "stop" || m == "heating") {
            return Err(Error::Unsupported("la marche et l'arrêt du poêle ne sont pas encore pris en charge : utilisez l'application MyHoben".into()));
        }
        let Some(setpoint) = params.get("setpoint").or_else(|| params.get("heat_setpoint")).and_then(Value::as_f64) else {
            return Err(Error::Unsupported("seule la consigne du poêle se règle depuis Breezone".into()));
        };
        if !(SETPOINT_MIN..=SETPOINT_MAX).contains(&setpoint) {
            return Err(Error::Invalid(format!("la consigne du poêle va de {SETPOINT_MIN} à {SETPOINT_MAX} °C")));
        }
        // The app's steps are of half a degree; the register holds tenths.
        let tenths = ((setpoint * 2.0).round() * 5.0) as u16;
        let mut session = self.session()?;
        session.write(protocol::V4_OVERRIDE_TEMPERATURE, tenths)?;
        session.write(protocol::V4_OVERRIDE_DELAY, 0)?;
        session.write(protocol::V4_OVERRIDE_DURATION, self.override_minutes)?;
        drop(session);
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let (mut session, opened) = Session::open(&self.user, self.code)?;
        let mut out = json!({
            "product_type": opened.product_type,
            "revision": opened.revision,
            "software": opened.firmware(),
            "profile": if opened.v4() { "V4" } else { "inconnu" },
        });
        if opened.v4() {
            let (registers, v) = session.read_v4()?;
            out["registers"] = json!(registers);
            out["overridden"] = json!(v.overridden());
            out["override"] = json!({"temperature": v.override_temperature, "delay_min": v.override_delay, "duration_min": v.override_duration});
            out["warnings"] = json!(v.warnings);
            out["informations"] = json!(v.informations);
            out["temperatures"] = json!({"wired": v.room_wired, "radio": v.room_radio, "combustion_air": v.combustion_air});
        }
        Ok(out)
    }
}

module!(Stove);
