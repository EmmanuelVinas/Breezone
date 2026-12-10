//! OPACK, Apple's compact binary format of the Companion messages: a tag byte, then the value.
//!
//!   0x01 true · 0x02 false · 0x04 null · 0x05 UUID (16 bytes)
//!   0x08..0x2F the integers 0 to 39 · 0x30..0x33 an integer of 1, 2, 4, 8 bytes (little endian)
//!   0x35 f32 · 0x36 f64
//!   0x40..0x60 a string of 0 to 32 bytes · 0x61..0x64 its length on 1 to 4 bytes, then it
//!   0x70..0x90 bytes, 0 to 32 · 0x91..0x94 their length on 1, 2, 4, 8 bytes, then them
//!   0xD0..0xDF a list of n items (0xDF: until 0x03) · 0xE0..0xEF a dictionary, the same
//!   0xA0..0xC0 the n-th value met before (strings, bytes, UUIDs, numbers of more than a byte)
//!   0xC1..0xC4 the same, its index on 1 to 4 bytes
//!
//! Written without the references to values met before: the receiver does not need them.

#[derive(Debug, Clone, PartialEq)]
pub enum O {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Bytes(Vec<u8>),
    List(Vec<O>),
    Dict(Vec<(O, O)>),
}

impl O {
    /// A dictionary of string keys.
    pub fn dict<const N: usize>(items: [(&str, O); N]) -> O {
        O::Dict(items.into_iter().map(|(k, v)| (O::Str(k.to_string()), v)).collect())
    }

    pub fn s(v: &str) -> O {
        O::Str(v.to_string())
    }

    /// The value of `key` in a dictionary.
    pub fn get(&self, key: &str) -> Option<&O> {
        match self {
            O::Dict(items) => items.iter().find(|(k, _)| matches!(k, O::Str(s) if s == key)).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            O::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            O::Bytes(b) => Some(b),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            O::Int(i) => Some(*i),
            O::Float(f) if f.fract() == 0.0 => Some(*f as i64),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            O::Int(i) => Some(*i as f64),
            O::Float(f) => Some(*f),
            _ => None,
        }
    }

    /// The pairs of a dictionary.
    pub fn entries(&self) -> &[(O, O)] {
        match self {
            O::Dict(items) => items,
            _ => &[],
        }
    }
}

fn len_bytes(out: &mut Vec<u8>, short: u8, long: u8, data: &[u8]) {
    let n = data.len();
    if n <= 0x20 {
        out.push(short + n as u8);
    } else if n <= 0xFF {
        out.extend([long, n as u8]);
    } else if n <= 0xFFFF {
        out.push(long + 1);
        out.extend((n as u16).to_le_bytes());
    } else {
        out.push(long + if short == 0x40 { 3 } else { 2 });
        out.extend((n as u32).to_le_bytes());
    }
    out.extend_from_slice(data);
}

pub fn pack(o: &O) -> Vec<u8> {
    let mut out = vec![];
    put(&mut out, o);
    out
}

fn put(out: &mut Vec<u8>, o: &O) {
    match o {
        O::Null => out.push(0x04),
        O::Bool(b) => out.push(if *b { 0x01 } else { 0x02 }),
        // Negative numbers have no integer tag: sent as floats.
        O::Int(i) if *i < 0 => put(out, &O::Float(*i as f64)),
        O::Int(i) if *i < 0x28 => out.push(0x08 + *i as u8),
        O::Int(i) if *i <= 0xFF => out.extend([0x30, *i as u8]),
        O::Int(i) if *i <= 0xFFFF => {
            out.push(0x31);
            out.extend((*i as u16).to_le_bytes());
        }
        O::Int(i) if *i <= 0xFFFF_FFFF => {
            out.push(0x32);
            out.extend((*i as u32).to_le_bytes());
        }
        O::Int(i) => {
            out.push(0x33);
            out.extend((*i as u64).to_le_bytes());
        }
        O::Float(f) => {
            out.push(0x36);
            out.extend(f.to_le_bytes());
        }
        O::Str(s) => len_bytes(out, 0x40, 0x61, s.as_bytes()),
        O::Bytes(b) => len_bytes(out, 0x70, 0x91, b),
        O::List(items) => {
            out.push(0xD0 + items.len().min(0xF) as u8);
            for i in items {
                put(out, i);
            }
            if items.len() >= 0xF {
                out.push(0x03);
            }
        }
        O::Dict(items) => {
            out.push(0xE0 + items.len().min(0xF) as u8);
            for (k, v) in items {
                put(out, k);
                put(out, v);
            }
            if items.len() >= 0xF {
                out.push(0x03);
            }
        }
    }
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
    /// The values met, that a reference may name.
    seen: Vec<O>,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let b = self.data.get(self.at..self.at + n).ok_or("OPACK: truncated")?;
        self.at += n;
        Ok(b)
    }

    fn uint(&mut self, n: usize) -> Result<u64, String> {
        Ok(self.take(n)?.iter().rev().fold(0u64, |acc, b| acc << 8 | u64::from(*b)))
    }

    fn value(&mut self, depth: u32) -> Result<O, String> {
        if depth > 32 {
            return Err("OPACK: too deep".into());
        }
        let tag = self.take(1)?[0];
        let (value, kept) = match tag {
            0x01 => (O::Bool(true), false),
            0x02 => (O::Bool(false), false),
            0x04 => (O::Null, false),
            0x05 => (O::Bytes(self.take(16)?.to_vec()), true),
            // An absolute time: its seconds, as an integer.
            0x06 => (O::Int(self.uint(8)? as i64), true),
            0x08..=0x2F => (O::Int(i64::from(tag - 8)), false),
            0x30..=0x33 => (O::Int(self.uint(1 << (tag & 0xF))? as i64), true),
            0x35 => (O::Float(f64::from(f32::from_le_bytes(self.take(4)?.try_into().map_err(|_| "OPACK: f32")?))), true),
            0x36 => (O::Float(f64::from_le_bytes(self.take(8)?.try_into().map_err(|_| "OPACK: f64")?)), true),
            0x40..=0x60 => {
                let s = self.take(usize::from(tag - 0x40))?;
                (O::Str(String::from_utf8_lossy(s).into_owned()), true)
            }
            0x61..=0x64 => {
                let n = self.uint(usize::from(tag & 0xF))? as usize;
                (O::Str(String::from_utf8_lossy(self.take(n)?).into_owned()), true)
            }
            0x70..=0x90 => (O::Bytes(self.take(usize::from(tag - 0x70))?.to_vec()), true),
            0x91..=0x94 => {
                let n = self.uint(1 << ((tag & 0xF) - 1))? as usize;
                (O::Bytes(self.take(n)?.to_vec()), true)
            }
            0xA0..=0xC0 => (self.seen.get(usize::from(tag - 0xA0)).cloned().ok_or("OPACK: unknown reference")?, false),
            0xC1..=0xC4 => {
                let i = self.uint(usize::from(tag - 0xC0))? as usize;
                (self.seen.get(i).cloned().ok_or("OPACK: unknown reference")?, false)
            }
            0xD0..=0xDF => {
                let mut items = vec![];
                if tag == 0xDF {
                    while self.data.get(self.at) != Some(&0x03) {
                        items.push(self.value(depth + 1)?);
                    }
                    self.at += 1;
                } else {
                    for _ in 0..(tag & 0xF) {
                        items.push(self.value(depth + 1)?);
                    }
                }
                (O::List(items), false)
            }
            0xE0..=0xEF => {
                let mut items = vec![];
                if tag == 0xEF {
                    while self.data.get(self.at) != Some(&0x03) {
                        let k = self.value(depth + 1)?;
                        items.push((k, self.value(depth + 1)?));
                    }
                    self.at += 1;
                } else {
                    for _ in 0..(tag & 0xF) {
                        let k = self.value(depth + 1)?;
                        items.push((k, self.value(depth + 1)?));
                    }
                }
                (O::Dict(items), false)
            }
            t => return Err(format!("OPACK: unknown tag {t:#04x}")),
        };
        if kept && !self.seen.contains(&value) {
            self.seen.push(value.clone());
        }
        Ok(value)
    }
}

pub fn unpack(data: &[u8]) -> Result<O, String> {
    Reader { data, at: 0, seen: vec![] }.value(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What pyatv's own tests give for these values (its `opack.pack`).
    #[test]
    fn matches_the_reference_encoding() {
        assert_eq!(pack(&O::Int(0x27)), [0x2F]);
        assert_eq!(pack(&O::Int(0x28)), [0x30, 0x28]);
        assert_eq!(pack(&O::Int(0x1FF)), [0x31, 0xFF, 0x01]);
        assert_eq!(pack(&O::s("a")), [0x41, b'a']);
        assert_eq!(pack(&O::Bytes(vec![1, 2])), [0x72, 1, 2]);
        assert_eq!(pack(&O::Float(1.0)), [0x36, 0, 0, 0, 0, 0, 0, 0xF0, 0x3F]);
        assert_eq!(pack(&O::dict([("a", O::Bool(true))])), [0xE1, 0x41, b'a', 0x01]);
        let long = "x".repeat(40);
        assert_eq!(pack(&O::Str(long.clone()))[..2], [0x61, 40]);
        assert_eq!(unpack(&pack(&O::Str(long.clone()))).unwrap(), O::Str(long));
        assert_eq!(pack(&O::Int(-2)), pack(&O::Float(-2.0)));
    }

    #[test]
    fn round_trips_and_references() {
        let v = O::dict([
            ("_i", O::s("_hidC")),
            ("_t", O::Int(2)),
            ("_c", O::dict([("_hBtS", O::Int(1)), ("_hidC", O::Int(6))])),
            ("_x", O::Int(40_000)),
            ("list", O::List((0..20).map(O::Int).collect())),
            ("data", O::Bytes(vec![7; 300])),
        ]);
        assert_eq!(unpack(&pack(&v)).unwrap(), v);
        // {"a": "apple", "b": <the first value met>}: a reference to "apple"... after "a".
        let referenced = [0xE2, 0x41, b'a', 0x45, b'a', b'p', b'p', b'l', b'e', 0x41, b'b', 0xA1];
        let o = unpack(&referenced).unwrap();
        assert_eq!(o.get("b").and_then(O::as_str), Some("apple"));
        assert!(unpack(&[0xE1, 0x41]).is_err());
        assert!(unpack(&[0xA5]).is_err());
    }
}
