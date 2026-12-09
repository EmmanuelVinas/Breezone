//! The little of protocol buffers the Android TV remote speaks: varints, length-delimited fields,
//! and messages framed by their length (a varint) on the stream.

/// A message being written, field after field.
#[derive(Default, Clone)]
pub struct Msg(pub Vec<u8>);

fn varint(mut v: u64, out: &mut Vec<u8>) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

impl Msg {
    pub fn new() -> Self {
        Msg(vec![])
    }

    pub fn int(mut self, field: u32, v: u64) -> Self {
        varint(u64::from(field) << 3, &mut self.0);
        varint(v, &mut self.0);
        self
    }

    #[cfg(test)]
    pub fn bool(self, field: u32, v: bool) -> Self {
        self.int(field, u64::from(v))
    }

    pub fn bytes(mut self, field: u32, v: &[u8]) -> Self {
        varint((u64::from(field) << 3) | 2, &mut self.0);
        varint(v.len() as u64, &mut self.0);
        self.0.extend_from_slice(v);
        self
    }

    pub fn str(self, field: u32, v: &str) -> Self {
        self.bytes(field, v.as_bytes())
    }

    pub fn msg(self, field: u32, v: Msg) -> Self {
        self.bytes(field, &v.0)
    }

    /// The message as it goes on the stream: its length first.
    pub fn framed(&self) -> Vec<u8> {
        let mut out = vec![];
        varint(self.0.len() as u64, &mut out);
        out.extend_from_slice(&self.0);
        out
    }
}

/// A value read: a number (varint, or a fixed one) or bytes (a string, a message).
#[derive(Debug, Clone, PartialEq)]
pub enum Val<'a> {
    Int(u64),
    Bytes(&'a [u8]),
}

fn read_varint(buf: &[u8], at: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let b = *buf.get(*at)?;
        *at += 1;
        v |= u64::from(b & 0x7f) << shift;
        if b < 0x80 {
            return Some(v);
        }
    }
    None
}

/// The fields of a message, in order; `None` when it is not one.
pub fn fields(buf: &[u8]) -> Option<Vec<(u32, Val<'_>)>> {
    let mut at = 0;
    let mut out = vec![];
    while at < buf.len() {
        let key = read_varint(buf, &mut at)?;
        let field = u32::try_from(key >> 3).ok()?;
        let v = match key & 7 {
            0 => Val::Int(read_varint(buf, &mut at)?),
            1 => {
                let b = buf.get(at..at + 8)?;
                at += 8;
                Val::Int(u64::from_le_bytes(b.try_into().ok()?))
            }
            2 => {
                let n = usize::try_from(read_varint(buf, &mut at)?).ok()?;
                let b = buf.get(at..at.checked_add(n)?)?;
                at += n;
                Val::Bytes(b)
            }
            5 => {
                let b = buf.get(at..at + 4)?;
                at += 4;
                Val::Int(u64::from(u32::from_le_bytes(b.try_into().ok()?)))
            }
            _ => return None,
        };
        out.push((field, v));
    }
    Some(out)
}

/// The first value of `field`.
pub fn get<'a>(fields: &[(u32, Val<'a>)], field: u32) -> Option<Val<'a>> {
    fields.iter().find(|(f, _)| *f == field).map(|(_, v)| v.clone())
}

pub fn int(fields: &[(u32, Val<'_>)], field: u32) -> Option<u64> {
    match get(fields, field)? {
        Val::Int(v) => Some(v),
        Val::Bytes(_) => None,
    }
}

pub fn bytes<'a>(fields: &[(u32, Val<'a>)], field: u32) -> Option<&'a [u8]> {
    match get(fields, field)? {
        Val::Bytes(b) => Some(b),
        Val::Int(_) => None,
    }
}

pub fn text(fields: &[(u32, Val<'_>)], field: u32) -> Option<String> {
    bytes(fields, field).and_then(|b| std::str::from_utf8(b).ok()).map(str::to_string)
}

/// The fields of the message in `field`.
pub fn sub<'a>(fields: &[(u32, Val<'a>)], field: u32) -> Option<Vec<(u32, Val<'a>)>> {
    self::fields(bytes(fields, field)?)
}

/// The next whole message of a stream read in pieces, taken off `buf`. `Err` when the length is
/// corrupt (the stream is lost).
pub fn take_frame(buf: &mut Vec<u8>) -> Result<Option<Vec<u8>>, ()> {
    if buf.is_empty() {
        return Ok(None);
    }
    let mut at = 0;
    let Some(n) = read_varint(buf, &mut at) else {
        // A varint not ended yet (at most 10 bytes), or a corrupt one.
        return if buf.len() >= 10 { Err(()) } else { Ok(None) };
    };
    let n = usize::try_from(n).map_err(|_| ())?;
    if n > 1 << 20 {
        return Err(());
    }
    if buf.len() < at + n {
        return Ok(None);
    }
    let frame = buf[at..at + n].to_vec();
    buf.drain(..at + n);
    Ok(Some(frame))
}
