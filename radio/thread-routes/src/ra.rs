//! Router advertisements (RFC 4861) and their route information options (RFC 4191), the way a
//! Thread border router tells the local network where its Thread network is.

use std::net::Ipv6Addr;

const ROUTER_ADVERTISEMENT: u8 = 134;
const ROUTE_INFORMATION: u8 = 24;

/// One route an advertisement offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RouteInfo {
    pub prefix: Ipv6Addr,
    pub len: u8,
    /// -1 low, 0 medium, 1 high.
    pub preference: i8,
    /// Seconds; `u32::MAX` for ever, 0 to withdraw it.
    pub lifetime: u32,
}

/// The routes of an ICMPv6 message, none when it is not a well formed router advertisement.
pub fn routes(message: &[u8]) -> Vec<RouteInfo> {
    // Type, code, checksum, hop limit, flags, router lifetime, reachable time, retransmit timer.
    if message.len() < 16 || message[0] != ROUTER_ADVERTISEMENT || message[1] != 0 {
        return vec![];
    }
    let mut found = vec![];
    let mut rest = &message[16..];
    while rest.len() >= 2 {
        let size = usize::from(rest[1]) * 8;
        // A zero length option makes the whole message invalid (RFC 4861 §4.6).
        if size == 0 || size > rest.len() {
            return vec![];
        }
        let option = &rest[..size];
        if option[0] == ROUTE_INFORMATION {
            if let Some(route) = route_information(option) {
                found.push(route);
            }
        }
        rest = &rest[size..];
    }
    found
}

fn route_information(option: &[u8]) -> Option<RouteInfo> {
    if option.len() < 8 {
        return None;
    }
    let len = option[2];
    // The prefix takes 0, 8 or 16 bytes, as long as its length needs (RFC 4191 §2.3).
    let bytes = option.len() - 8;
    let needed = match len {
        0 => 0,
        1..=64 => 8,
        65..=128 => 16,
        _ => return None,
    };
    if bytes < needed {
        return None;
    }
    let preference = match (option[3] >> 3) & 0b11 {
        0b01 => 1,
        0b00 => 0,
        0b11 => -1,
        // Reserved: the option is ignored.
        _ => return None,
    };
    let lifetime = u32::from_be_bytes([option[4], option[5], option[6], option[7]]);
    let mut prefix = [0u8; 16];
    prefix[..bytes.min(16)].copy_from_slice(&option[8..8 + bytes.min(16)]);
    Some(RouteInfo { prefix: masked(Ipv6Addr::from(prefix), len), len, preference, lifetime })
}

/// The address with its bits past `len` cleared.
pub fn masked(address: Ipv6Addr, len: u8) -> Ipv6Addr {
    let bits = u128::from(address);
    let mask = if len == 0 { 0 } else { u128::MAX << (128 - u32::from(len.min(128))) };
    Ipv6Addr::from(bits & mask)
}

/// Only routes into a local network are taken: a unique local prefix (fc00::/7), never a default
/// route nor a public one, which another machine on the network could otherwise divert.
pub fn acceptable(route: &RouteInfo) -> bool {
    route.len >= 16 && (u128::from(route.prefix) >> 121) == 0xfc >> 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn advertisement(options: &[&[u8]]) -> Vec<u8> {
        let mut m = vec![134, 0, 0, 0, 64, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        for o in options {
            m.extend_from_slice(o);
        }
        m
    }

    fn rio(len: u8, flags: u8, lifetime: u32, prefix: &[u8]) -> Vec<u8> {
        let mut o = vec![24, (1 + prefix.len() / 8) as u8, len, flags];
        o.extend_from_slice(&lifetime.to_be_bytes());
        o.extend_from_slice(prefix);
        o
    }

    #[test]
    fn the_route_to_a_thread_network_is_read() {
        let thread = rio(64, 0, 1800, &[0xfd, 0x12, 0x34, 0x56, 0x78, 0x9a, 0, 1]);
        // A prefix information option before it (type 3, 32 bytes): skipped.
        let mut pio = vec![3, 4, 64, 0xc0];
        pio.resize(32, 0);
        let found = routes(&advertisement(&[&pio, &thread]));
        assert_eq!(found, vec![RouteInfo { prefix: "fd12:3456:789a:1::".parse().unwrap(), len: 64, preference: 0, lifetime: 1800 }]);
        assert!(acceptable(&found[0]));
    }

    #[test]
    fn preference_and_bits_past_the_length() {
        let found = routes(&advertisement(&[&rio(48, 0b0000_1000, u32::MAX, &[0xfd, 0, 0, 1, 0, 0, 0xff, 0xff])]));
        assert_eq!(found[0].prefix, "fd00:1::".parse::<Ipv6Addr>().unwrap());
        assert_eq!((found[0].preference, found[0].lifetime), (1, u32::MAX));
        let low = routes(&advertisement(&[&rio(64, 0b0001_1000, 0, &[0xfd, 0, 0, 0, 0, 0, 0, 2])]));
        assert_eq!((low[0].preference, low[0].lifetime), (-1, 0));
    }

    #[test]
    fn what_is_not_an_advertisement_or_is_malformed_gives_nothing() {
        let good = rio(64, 0, 60, &[0xfd, 0, 0, 0, 0, 0, 0, 1]);
        let mut solicitation = advertisement(&[&good]);
        solicitation[0] = 133;
        assert!(routes(&solicitation).is_empty());
        assert!(routes(&advertisement(&[&[24, 0, 0, 0]])).is_empty(), "zero length option");
        assert!(routes(&advertisement(&[&[24, 3, 64, 0, 0, 0, 0, 0]])).is_empty(), "longer than the message");
        // A /64 with no prefix bytes, a reserved preference: ignored, the others kept.
        let short = vec![24, 1, 64, 0, 0, 0, 0, 60];
        let reserved = rio(64, 0b0001_0000, 60, &[0xfd, 0, 0, 0, 0, 0, 0, 3]);
        assert_eq!(routes(&advertisement(&[&short, &reserved, &good])).len(), 1);
        assert!(routes(&[134, 0, 0]).is_empty());
    }

    #[test]
    fn only_local_prefixes_are_accepted() {
        let route = |p: &str, len| RouteInfo { prefix: p.parse().unwrap(), len, preference: 0, lifetime: 60 };
        assert!(acceptable(&route("fd12::", 64)));
        assert!(acceptable(&route("fc00:1::", 48)));
        assert!(!acceptable(&route("::", 0)), "default route");
        assert!(!acceptable(&route("2001:db8::", 64)), "public");
        assert!(!acceptable(&route("fc00::", 7)), "too wide");
        assert!(!acceptable(&route("fe80::", 64)), "link-local");
    }
}
