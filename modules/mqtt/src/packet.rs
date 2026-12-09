//! The few packets of MQTT 3.1.1 a client needs, written and read by hand: the protocol is small,
//! and the known crates bring an async runtime a module has no use for.

/// A packet bigger than this is refused: a home broker has no reason to send one.
const LARGEST: usize = 1 << 20;

#[derive(Debug, Clone, PartialEq)]
pub enum Packet {
    /// The broker's answer to CONNECT: 0 is accepted, 4 bad user or password, 5 not authorised.
    ConnAck(u8),
    SubAck,
    Publish {
        topic: String,
        payload: Vec<u8>,
        id: Option<u16>,
    },
    PingResp,
    Other,
}

/// Puts back together the packets of a stream that comes in pieces.
#[derive(Default)]
pub struct Decoder {
    buffer: Vec<u8>,
    /// What came cannot be MQTT: the connection is to be opened again.
    pub broken: bool,
}

impl Decoder {
    pub fn push(&mut self, data: &[u8]) -> Vec<Packet> {
        self.buffer.extend_from_slice(data);
        let mut out = vec![];
        while !self.broken {
            match frame(&self.buffer) {
                Ok(Some((packet, used))) => {
                    out.push(packet);
                    self.buffer.drain(..used);
                }
                Ok(None) => break,
                Err(()) => {
                    self.broken = true;
                    self.buffer.clear();
                }
            }
        }
        out
    }
}

/// The first whole packet of `data` and its length; `None` while it is not all there.
fn frame(data: &[u8]) -> Result<Option<(Packet, usize)>, ()> {
    let Some(&first) = data.first() else { return Ok(None) };
    let (mut length, mut shift, mut at) = (0usize, 0, 1);
    loop {
        let Some(&b) = data.get(at) else { return Ok(None) };
        length |= usize::from(b & 0x7f) << shift;
        at += 1;
        if b & 0x80 == 0 {
            break;
        }
        shift += 7;
        if shift > 21 {
            return Err(());
        }
    }
    if length > LARGEST {
        return Err(());
    }
    let Some(body) = data.get(at..at + length) else { return Ok(None) };
    let packet = match first >> 4 {
        2 => Packet::ConnAck(*body.get(1).ok_or(())?),
        3 => {
            let qos = (first >> 1) & 3;
            let size = usize::from(u16::from_be_bytes([*body.first().ok_or(())?, *body.get(1).ok_or(())?]));
            let topic = String::from_utf8(body.get(2..2 + size).ok_or(())?.to_vec()).map_err(|_| ())?;
            let mut rest = 2 + size;
            let id = if qos > 0 {
                let id = u16::from_be_bytes([*body.get(rest).ok_or(())?, *body.get(rest + 1).ok_or(())?]);
                rest += 2;
                Some(id)
            } else {
                None
            };
            Packet::Publish { topic, payload: body[rest..].to_vec(), id }
        }
        9 => Packet::SubAck,
        13 => Packet::PingResp,
        _ => Packet::Other,
    };
    Ok(Some((packet, at + length)))
}

fn packet(first: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![first];
    let mut n = body.len();
    loop {
        let mut b = (n % 128) as u8;
        n /= 128;
        if n > 0 {
            b |= 0x80;
        }
        out.push(b);
        if n == 0 {
            break;
        }
    }
    out.extend_from_slice(body);
    out
}

fn string(out: &mut Vec<u8>, text: &[u8]) {
    out.extend_from_slice(&(text.len() as u16).to_be_bytes());
    out.extend_from_slice(text);
}

pub fn connect(client: &str, user: Option<&str>, password: Option<&str>, keep_alive_s: u16) -> Vec<u8> {
    let mut flags = 0x02; // clean session
    if user.is_some() {
        flags |= 0x80;
        if password.is_some() {
            flags |= 0x40;
        }
    }
    let mut body = vec![];
    string(&mut body, b"MQTT");
    body.push(4);
    body.push(flags);
    body.extend_from_slice(&keep_alive_s.to_be_bytes());
    string(&mut body, client.as_bytes());
    if let Some(user) = user {
        string(&mut body, user.as_bytes());
        if let Some(password) = password {
            string(&mut body, password.as_bytes());
        }
    }
    packet(0x10, &body)
}

/// A subscription to `filters`, each at QoS 0.
pub fn subscribe(id: u16, filters: &[String]) -> Vec<u8> {
    let mut body = id.to_be_bytes().to_vec();
    for filter in filters {
        string(&mut body, filter.as_bytes());
        body.push(0);
    }
    packet(0x82, &body)
}

pub fn publish(topic: &str, payload: &[u8], retain: bool) -> Vec<u8> {
    let mut body = vec![];
    string(&mut body, topic.as_bytes());
    body.extend_from_slice(payload);
    packet(if retain { 0x31 } else { 0x30 }, &body)
}

pub fn puback(id: u16) -> Vec<u8> {
    packet(0x40, &id.to_be_bytes())
}

pub fn pingreq() -> Vec<u8> {
    vec![0xc0, 0]
}

pub fn disconnect() -> Vec<u8> {
    vec![0xe0, 0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_publish_cut_anywhere_comes_back_whole() {
        let mut stream = publish("a/b", &vec![b'x'; 300], false);
        stream.extend([0xd0, 0]); // a PINGRESP
        for cut in 1..stream.len() {
            let mut d = Decoder::default();
            let mut got = d.push(&stream[..cut]);
            got.extend(d.push(&stream[cut..]));
            assert_eq!(got.len(), 2, "cut at {cut}");
            assert_eq!(got[0], Packet::Publish { topic: "a/b".into(), payload: vec![b'x'; 300], id: None });
            assert_eq!(got[1], Packet::PingResp);
        }
    }

    #[test]
    fn a_qos_1_publish_carries_its_id() {
        let mut body = vec![0, 1, b't', 0, 7];
        body.extend(b"on");
        let mut d = Decoder::default();
        assert_eq!(d.push(&packet(0x32, &body)), vec![Packet::Publish { topic: "t".into(), payload: b"on".to_vec(), id: Some(7) }]);
    }

    #[test]
    fn connect_with_credentials() {
        let p = connect("breezone", Some("u"), Some("p"), 60);
        assert_eq!(&p[..2], &[0x10, 26]);
        assert_eq!(&p[2..9], b"\0\x04MQTT\x04");
        assert_eq!(p[9], 0xc2);
        assert!(p.ends_with(b"\0\x08breezone\0\x01u\0\x01p"));
    }

    #[test]
    fn garbage_breaks_the_stream() {
        let mut d = Decoder::default();
        d.push(&[0x30, 0xff, 0xff, 0xff, 0xff, 0x01]);
        assert!(d.broken);
    }
}
