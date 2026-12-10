//! The login of a FRITZ!Box (`/login_sid.lua?version=2`): a challenge, answered with the password
//! (PBKDF2-SHA256 from FRITZ!OS 7.24, MD5 before), for a session id (SID) the requests then carry.

use hmac::{Hmac, KeyInit, Mac};
use md5::{Digest, Md5};
use sha2::Sha256;

/// A SID that is no session.
pub const NO_SID: &str = "0000000000000000";

/// What `/login_sid.lua` says.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SessionInfo {
    pub sid: String,
    pub challenge: String,
    /// Seconds the box refuses logins after wrong passwords.
    pub block_time: u64,
    /// The users of the box; the last one used first (`last="1"`).
    pub users: Vec<(String, bool)>,
    /// The rights of the session: (name, access).
    pub rights: Vec<(String, u8)>,
}

impl SessionInfo {
    pub fn parse(xml: &str) -> Option<Self> {
        let doc = roxmltree::Document::parse(xml).ok()?;
        let root = doc.descendants().find(|n| n.has_tag_name("SessionInfo"))?;
        let text = |tag: &str| root.children().find(|n| n.has_tag_name(tag)).and_then(|n| n.text()).map(|t| t.trim().to_string()).unwrap_or_default();
        let users = root.descendants().filter(|n| n.has_tag_name("User")).filter_map(|n| Some((n.text()?.trim().to_string(), n.attribute("last") == Some("1")))).collect();
        let mut rights = vec![];
        if let Some(r) = root.children().find(|n| n.has_tag_name("Rights")) {
            let mut name = None;
            for n in r.children().filter(|n| n.is_element()) {
                match n.tag_name().name() {
                    "Name" => name = n.text().map(|t| t.trim().to_string()),
                    "Access" => {
                        if let Some(name) = name.take() {
                            rights.push((name, n.text().and_then(|t| t.trim().parse().ok()).unwrap_or(0)));
                        }
                    }
                    _ => {}
                }
            }
        }
        Some(SessionInfo { sid: text("SID"), challenge: text("Challenge"), block_time: text("BlockTime").parse().unwrap_or(0), users, rights })
    }

    /// The user to log in with when none is given: the one used last on the box, as its own page.
    pub fn last_user(&self) -> Option<&str> {
        self.users.iter().find(|(_, last)| *last).or(self.users.first()).map(|(u, _)| u.as_str())
    }

    /// Whether the session may read and drive the Smart Home devices (right `HomeAuto`).
    pub fn smart_home(&self) -> bool {
        self.rights.is_empty() || self.rights.iter().any(|(n, a)| n == "HomeAuto" && *a >= 1)
    }
}

fn pbkdf2_sha256(password: &[u8], salt: &[u8], iterations: u32) -> [u8; 32] {
    let mac = |data: &[&[u8]]| {
        let mut m = <Hmac<Sha256> as KeyInit>::new_from_slice(password).expect("any key length");
        for d in data {
            m.update(d);
        }
        let out: [u8; 32] = m.finalize().into_bytes().into();
        out
    };
    let mut u = mac(&[salt, &1u32.to_be_bytes()]);
    let mut out = u;
    for _ in 1..iterations {
        u = mac(&[&u]);
        for (o, x) in out.iter_mut().zip(u) {
            *o ^= x;
        }
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

/// The answer to a challenge: `2$iter1$salt1$iter2$salt2` (PBKDF2), else the MD5 of the old
/// firmwares (over UTF-16LE, characters past U+00FF made `.`, as the box does).
pub fn response(challenge: &str, password: &str) -> Option<String> {
    if let Some(rest) = challenge.strip_prefix("2$") {
        let parts: Vec<&str> = rest.split('$').collect();
        let [iter1, salt1, iter2, salt2] = parts[..] else { return None };
        let (iter1, iter2): (u32, u32) = (iter1.parse().ok()?, iter2.parse().ok()?);
        if iter1 == 0 || iter2 == 0 {
            return None;
        }
        let hash1 = pbkdf2_sha256(password.as_bytes(), &unhex(salt1)?, iter1);
        let hash2 = pbkdf2_sha256(&hash1, &unhex(salt2)?, iter2);
        return Some(format!("{salt2}${}", hex(&hash2)));
    }
    let text: String = format!("{challenge}-{password}").chars().map(|c| if (c as u32) > 0xFF { '.' } else { c }).collect();
    let utf16: Vec<u8> = text.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    Some(format!("{challenge}-{}", hex(&Md5::digest(&utf16))))
}
