//! The LIFX LAN protocol: a 36-byte little-endian header, then the payload of the message type.

pub const PORT: u16 = 56700;
/// Who asks: not zero, so that the bulb answers to us alone.
pub const SOURCE: u32 = 0x0100_5a42;

pub const GET_SERVICE: u16 = 2;
pub const STATE_SERVICE: u16 = 3;
pub const GET_HOST_FIRMWARE: u16 = 14;
pub const STATE_HOST_FIRMWARE: u16 = 15;
pub const GET_LABEL: u16 = 23;
pub const STATE_LABEL: u16 = 25;
pub const GET_VERSION: u16 = 32;
pub const STATE_VERSION: u16 = 33;
pub const ACK: u16 = 45;
pub const LIGHT_GET: u16 = 101;
pub const LIGHT_SET_COLOR: u16 = 102;
pub const LIGHT_STATE: u16 = 107;
pub const LIGHT_SET_POWER: u16 = 117;
pub const STATE_UNHANDLED: u16 = 223;
pub const GET_RPOWER: u16 = 816;
pub const SET_RPOWER: u16 = 817;
pub const STATE_RPOWER: u16 = 818;

/// A message to any device at the address it is sent to (`tagged`, no target).
pub fn message(kind: u16, sequence: u8, ack: bool, response: bool, payload: &[u8]) -> Vec<u8> {
    let mut m = Vec::with_capacity(36 + payload.len());
    m.extend(((36 + payload.len()) as u16).to_le_bytes());
    m.extend((1024u16 | 1 << 12 | 1 << 13).to_le_bytes());
    m.extend(SOURCE.to_le_bytes());
    m.extend([0u8; 8]);
    m.extend([0u8; 6]);
    m.push(u8::from(ack) << 1 | u8::from(response));
    m.push(sequence);
    m.extend([0u8; 8]);
    m.extend(kind.to_le_bytes());
    m.extend([0u8; 2]);
    m.extend(payload);
    m
}

/// A message read: its type, sequence, source, the device's MAC and its payload.
#[derive(Debug, Clone, PartialEq)]
pub struct Packet {
    pub kind: u16,
    pub sequence: u8,
    pub source: u32,
    pub mac: String,
    pub payload: Vec<u8>,
}

pub fn parse(b: &[u8]) -> Option<Packet> {
    if b.len() < 36 {
        return None;
    }
    let size = u16::from_le_bytes([b[0], b[1]]) as usize;
    if size < 36 || size > b.len() {
        return None;
    }
    let mac = b[8..14].iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join(":");
    Some(Packet { kind: u16::from_le_bytes([b[32], b[33]]), sequence: b[23], source: u32::from_le_bytes([b[4], b[5], b[6], b[7]]), mac, payload: b[36..size].to_vec() })
}

pub fn u16_at(p: &[u8], i: usize) -> u16 {
    p.get(i..i + 2).map(|s| u16::from_le_bytes([s[0], s[1]])).unwrap_or_default()
}

pub fn u32_at(p: &[u8], i: usize) -> u32 {
    p.get(i..i + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])).unwrap_or_default()
}

/// A label of 32 bytes, ended by a zero.
pub fn label(p: &[u8]) -> String {
    let end = p.iter().position(|&c| c == 0).unwrap_or(p.len());
    String::from_utf8_lossy(&p[..end]).trim().to_string()
}

/// Hue, saturation, brightness (0–65535) and white (K).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hsbk {
    pub hue: u16,
    pub saturation: u16,
    pub brightness: u16,
    pub kelvin: u16,
}

impl Hsbk {
    pub fn read(p: &[u8]) -> Hsbk {
        Hsbk { hue: u16_at(p, 0), saturation: u16_at(p, 2), brightness: u16_at(p, 4), kelvin: u16_at(p, 6) }
    }

    pub fn bytes(&self) -> [u8; 8] {
        let mut b = [0u8; 8];
        b[0..2].copy_from_slice(&self.hue.to_le_bytes());
        b[2..4].copy_from_slice(&self.saturation.to_le_bytes());
        b[4..6].copy_from_slice(&self.brightness.to_le_bytes());
        b[6..8].copy_from_slice(&self.kelvin.to_le_bytes());
        b
    }
}
