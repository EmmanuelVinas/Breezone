//! The MyHoben protocol, as the MyHoben app speaks it (described by the community project
//! ha-hoben-community, `protocol.md`): over TLS to `myhoben.fr:465`, each message is one byte of
//! type and its payload, with no length of its own; the stove's data travel as Modbus TCP frames.

/// Where the MyHoben service listens.
pub const SERVER: &str = "tls://myhoben.fr:465";

pub const OPEN_CLIENT: u8 = 0x03;
pub const OPENED_CLIENT: u8 = 0x04;
pub const CLOSE_CLIENT: u8 = 0x05;
pub const DATA_RESPONSE_SERVER: u8 = 0x07;
pub const PING: u8 = 0x0A;
pub const PONG: u8 = 0x0B;
pub const DATA_REQUEST_CLIENT: u8 = 0x0D;
pub const DATA_RESPONSE_CLIENT: u8 = 0x0E;
pub const DATA_UPDATED: u8 = 0x1B;
pub const DEVICE_AUTH_REQ: u8 = 0x2F;
pub const DEVICE_AUTH_RES: u8 = 0x30;

/// The build of the MyHoben app the protocol was read from (Android, 2.2 build 34).
const APP_BUILD: u16 = 34;
/// What the app says of the phone it runs on; the service keeps it, nothing more.
const DEVICE_INFO: &str = "Breezone/Server/Desktop/Linux/1/0/0/1/Landscape/0,0";

/// The transaction of the app's main reading, and that of its commands.
pub const READ_TRANSACTION: u16 = 0xFFFF;
pub const COMMAND_TRANSACTION: u16 = 0xFFF0;
const UNIT: u8 = 1;

/// The bytes of an `OpenedClient` that are known: what the stove is, and the client's id.
pub const OPENED_LEN: usize = 48;

/// The identifier of a stove (shown in its Wi-Fi menu, with or without dashes) as the protocol
/// wants it: 32 hexadecimal digits.
pub fn user_guid(identifier: &str) -> Option<String> {
    let s: String = identifier.chars().filter(|c| !c.is_whitespace() && *c != '-' && *c != '{' && *c != '}').collect();
    (s.len() == 32 && s.chars().all(|c| c.is_ascii_hexdigit())).then(|| s.to_ascii_lowercase())
}

/// A client's id (given by the service at the first opening): 32 zeros before.
pub fn device_guid(stored: Option<&[u8]>) -> String {
    stored.and_then(|b| std::str::from_utf8(b).ok()).filter(|s| s.len() == 32 && s.is_ascii()).map(str::to_string).unwrap_or_else(|| "0".repeat(32))
}

/// `OpenClient`: the stove's identifier, the app's build, the client's id, what the client is.
pub fn open_client(user: &str, device: &str) -> Vec<u8> {
    let mut out = vec![OPEN_CLIENT];
    out.extend_from_slice(user.as_bytes());
    out.extend_from_slice(&[0x00, 0x01]);
    out.extend_from_slice(&APP_BUILD.to_le_bytes());
    out.extend_from_slice(device.as_bytes());
    out.extend_from_slice(DEVICE_INFO.as_bytes());
    out
}

/// The answer to `DeviceAuthReq`: the code the user was given, on two bytes.
pub fn device_auth(code: u16) -> Vec<u8> {
    let mut out = vec![DEVICE_AUTH_RES];
    out.extend_from_slice(&code.to_le_bytes());
    out
}

fn modbus(transaction: u16, pdu: &[u8]) -> Vec<u8> {
    let mut out = vec![DATA_REQUEST_CLIENT];
    out.extend_from_slice(&transaction.to_be_bytes());
    out.extend_from_slice(&[0, 0]);
    out.extend_from_slice(&(pdu.len() as u16 + 1).to_be_bytes());
    out.push(UNIT);
    out.extend_from_slice(pdu);
    out
}

/// Reads `count` input registers from `address` (function 04).
pub fn read_input(address: u16, count: u16) -> Vec<u8> {
    let mut pdu = vec![0x04];
    pdu.extend_from_slice(&address.to_be_bytes());
    pdu.extend_from_slice(&count.to_be_bytes());
    modbus(READ_TRANSACTION, &pdu)
}

/// Writes one register (function 06), as a command of the app.
pub fn write_single(address: u16, value: u16) -> Vec<u8> {
    let mut pdu = vec![0x06];
    pdu.extend_from_slice(&address.to_be_bytes());
    pdu.extend_from_slice(&value.to_be_bytes());
    modbus(COMMAND_TRANSACTION, &pdu)
}

/// What the stove is, from an `OpenedClient`.
#[derive(Debug, Clone, PartialEq)]
pub struct Opened {
    pub product_type: u8,
    pub revision: u8,
    pub software: (u8, u8),
    /// The client's id the service gives (kept for the next openings).
    pub device: String,
}

impl Opened {
    pub fn parse(m: &[u8]) -> Option<Opened> {
        if m.len() < OPENED_LEN || m[0] != OPENED_CLIENT {
            return None;
        }
        let device = std::str::from_utf8(&m[14..46]).ok()?.to_string();
        Some(Opened { product_type: m[8], revision: m[7], software: (m[10], m[9]), device })
    }

    /// The stoves whose registers are known: the profile the app calls V4.
    pub fn v4(&self) -> bool {
        self.product_type == 5
    }

    pub fn firmware(&self) -> String {
        format!("{}.{}", self.software.0, self.software.1)
    }
}

/// A Modbus answer: its transaction, its function and its data.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub transaction: u16,
    pub function: u8,
    pub data: Vec<u8>,
}

impl Answer {
    /// The registers of an answer to a reading.
    pub fn registers(&self) -> Option<Vec<u16>> {
        let (count, rest) = self.data.split_first()?;
        if self.function & 0x80 != 0 || usize::from(*count) != rest.len() || rest.len() % 2 != 0 {
            return None;
        }
        Some(rest.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect())
    }

    /// The exception the stove answered, if it refused.
    pub fn exception(&self) -> Option<u8> {
        (self.function & 0x80 != 0).then(|| self.data.first().copied().unwrap_or(0))
    }
}

/// A message of the service.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    Ping,
    Opened(Opened),
    /// The service wants the code that authorises a new client.
    AuthRequired,
    /// The service closes, with its reason.
    Closed(u8),
    Data(Answer),
}

/// The next whole message at the start of `buf` and its length: `Ok(None)` while it is incomplete.
pub fn next(buf: &[u8]) -> Result<Option<(Message, usize)>, u8> {
    let Some(&kind) = buf.first() else { return Ok(None) };
    let modbus_at = |skip: usize| -> Option<(Message, usize)> {
        let header = buf.get(skip..skip + 7)?;
        let length = usize::from(u16::from_be_bytes([header[4], header[5]]));
        let end = skip + 6 + length;
        let frame = buf.get(skip..end)?;
        let pdu = frame.get(7..)?;
        let (function, data) = pdu.split_first()?;
        Some((Message::Data(Answer { transaction: u16::from_be_bytes([frame[0], frame[1]]), function: *function, data: data.to_vec() }), end))
    };
    Ok(match kind {
        PING => Some((Message::Ping, 1)),
        DEVICE_AUTH_REQ => Some((Message::AuthRequired, 1)),
        CLOSE_CLIENT => buf.get(1).map(|reason| (Message::Closed(*reason), 2)),
        OPENED_CLIENT => match buf.get(..OPENED_LEN) {
            Some(m) => Some((Message::Opened(Opened::parse(m).ok_or(kind)?), OPENED_LEN)),
            None => None,
        },
        DATA_RESPONSE_CLIENT | DATA_RESPONSE_SERVER => modbus_at(1),
        DATA_UPDATED => modbus_at(5),
        other => return Err(other),
    })
}

/// Why the service closed, in words.
pub fn closed_reason(code: u8) -> String {
    match code {
        2 => "MyHoben ne connaît pas cet identifiant : vérifiez-le dans le menu Wi-Fi du poêle".into(),
        3 => "le poêle doit être connecté à MyHoben pour autoriser Breezone : vérifiez son Wi-Fi".into(),
        4 => "MyHoben a refusé le code d'autorisation".into(),
        5 => "le code d'autorisation a expiré : demandez-en un nouveau".into(),
        6 => "le service MyHoben est en maintenance".into(),
        other => format!("MyHoben a fermé la connexion (raison {other})"),
    }
}

/// The 20 registers of a V4 stove, from 1024.
pub const V4_START: u16 = 1024;
pub const V4_COUNT: u16 = 20;

/// The registers of a V4 stove's commands.
pub const V4_OVERRIDE_TEMPERATURE: u16 = 1281;
pub const V4_OVERRIDE_DELAY: u16 = 1282;
pub const V4_OVERRIDE_DURATION: u16 = 1283;

/// A temperature of a register: tenths of a degree, signed; 4095 when the probe has none.
fn temperature(raw: u16) -> Option<f64> {
    (raw != 0x0FFF).then(|| f64::from(raw as i16) / 10.0)
}

/// What a V4 stove says of itself.
#[derive(Debug, Clone, PartialEq)]
pub struct V4 {
    pub on: Option<bool>,
    pub mode: u8,
    pub override_temperature: Option<f64>,
    pub override_delay: u16,
    pub override_duration: u16,
    pub ventilation: u16,
    pub fault: u16,
    pub power: Option<u8>,
    pub state: u8,
    pub room: Option<f64>,
    pub setpoint: Option<f64>,
    pub warnings: u16,
    pub informations: u16,
    pub room_wired: Option<f64>,
    pub combustion_air: Option<f64>,
    pub smoke: Option<f64>,
    pub room_radio: Option<f64>,
}

impl V4 {
    pub fn parse(r: &[u16]) -> Option<V4> {
        if r.len() < usize::from(V4_COUNT) {
            return None;
        }
        let on = match r[0] & 0xFF {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        };
        let power = (r[6] >> 8) as u8;
        Some(V4 {
            on,
            mode: (r[0] >> 8) as u8,
            override_temperature: temperature(r[1]),
            override_delay: r[2],
            override_duration: r[3],
            ventilation: r[4],
            fault: r[5],
            power: (power <= 100).then_some(power),
            state: (r[6] & 0xFF) as u8,
            room: temperature(r[7]),
            // The app hides a setpoint below 5 °C.
            setpoint: temperature(r[8]).filter(|t| *t >= 5.0),
            warnings: r[10],
            informations: r[11],
            room_wired: temperature(r[15]),
            combustion_air: temperature(r[16]),
            smoke: temperature(r[17]),
            room_radio: temperature(r[19]),
        })
    }

    /// The stove burns (starting, settling or burning), so it heats.
    pub fn burning(&self) -> bool {
        (2..=5).contains(&self.state)
    }

    /// An override of the setpoint is running or planned.
    pub fn overridden(&self) -> bool {
        self.informations & 0x0060 != 0
    }

    pub fn state_label(&self) -> String {
        match self.state {
            0 => "Arrêt".into(),
            1 => "Fin de combustion".into(),
            2 => "Démarrage".into(),
            3 => "Démarrage après coupure".into(),
            4 => "Stabilisation".into(),
            5 => "Combustion".into(),
            other => format!("État {other}"),
        }
    }

    pub fn mode_label(&self) -> String {
        match self.mode {
            0 => "Automatique".into(),
            1 => "Magasin".into(),
            2 => "Manuel".into(),
            other => format!("Mode {other}"),
        }
    }

    pub fn ventilation_label(&self) -> String {
        match self.ventilation {
            0 => "Normale".into(),
            1 => "Silence".into(),
            2 => "Boost".into(),
            other => format!("Ventilation {other}"),
        }
    }

    /// The combustion fault: its code (the app's table of their meanings is not known well enough
    /// to name them).
    pub fn fault_label(&self) -> String {
        match self.fault {
            0 => "Aucun".into(),
            code => format!("Défaut {code}"),
        }
    }
}
