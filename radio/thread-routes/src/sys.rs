//! The Linux side: router advertisements read on a raw ICMPv6 socket, router solicitations sent to
//! hear them sooner, and routes set through rtnetlink.

use std::ffi::CStr;
use std::io;
use std::mem::{size_of, zeroed};
use std::net::Ipv6Addr;
use std::time::Duration;

/// The metric of our routes: apart from the kernel's own (1024), which they never replace.
pub const METRIC: u32 = 1100;

fn check(r: libc::c_int) -> io::Result<libc::c_int> {
    if r < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(r)
    }
}

fn set<T>(fd: libc::c_int, level: libc::c_int, name: libc::c_int, value: &T) -> io::Result<()> {
    check(unsafe { libc::setsockopt(fd, level, name, value as *const T as *const libc::c_void, size_of::<T>() as libc::socklen_t) }).map(|_| ())
}

// musl marks the field types deprecated while they move to 64 bits: the casts follow them.
#[allow(deprecated)]
fn timeval(d: Duration) -> libc::timeval {
    libc::timeval { tv_sec: d.as_secs() as libc::time_t, tv_usec: d.subsec_micros() as libc::suseconds_t }
}

pub struct Icmp {
    fd: libc::c_int,
}

/// A router advertisement as received.
pub struct Received {
    pub from: Ipv6Addr,
    pub interface: u32,
    pub hop_limit: Option<i32>,
    pub len: usize,
}

impl Icmp {
    pub fn open(wait: Duration) -> io::Result<Icmp> {
        let fd = check(unsafe { libc::socket(libc::AF_INET6, libc::SOCK_RAW | libc::SOCK_CLOEXEC, libc::IPPROTO_ICMPV6) })?;
        let icmp = Icmp { fd };
        // Only router advertisements get through (a set bit blocks its type).
        let mut filter = [u32::MAX; 8];
        filter[134 >> 5] &= !(1 << (134 & 31));
        const ICMP6_FILTER: libc::c_int = 1;
        set(fd, libc::IPPROTO_ICMPV6, ICMP6_FILTER, &filter)?;
        set(fd, libc::IPPROTO_IPV6, libc::IPV6_RECVPKTINFO, &1 as &libc::c_int)?;
        set(fd, libc::IPPROTO_IPV6, libc::IPV6_RECVHOPLIMIT, &1 as &libc::c_int)?;
        // Solicitations go out with the hop limit neighbour discovery asks for.
        set(fd, libc::IPPROTO_IPV6, libc::IPV6_MULTICAST_HOPS, &255 as &libc::c_int)?;
        set(fd, libc::SOL_SOCKET, libc::SO_RCVTIMEO, &timeval(wait))?;
        Ok(icmp)
    }

    /// The next advertisement into `buf`, `None` when none came in time.
    pub fn receive(&self, buf: &mut [u8]) -> io::Result<Option<Received>> {
        let mut from: libc::sockaddr_in6 = unsafe { zeroed() };
        let mut control = [0u64; 32];
        let mut iov = libc::iovec { iov_base: buf.as_mut_ptr() as *mut libc::c_void, iov_len: buf.len() };
        let mut msg: libc::msghdr = unsafe { zeroed() };
        msg.msg_name = &mut from as *mut _ as *mut libc::c_void;
        msg.msg_namelen = size_of::<libc::sockaddr_in6>() as libc::socklen_t;
        msg.msg_iov = &mut iov;
        msg.msg_iovlen = 1;
        msg.msg_control = control.as_mut_ptr() as *mut libc::c_void;
        msg.msg_controllen = size_of::<[u64; 32]>() as _;
        let n = unsafe { libc::recvmsg(self.fd, &mut msg, 0) };
        if n < 0 {
            let e = io::Error::last_os_error();
            return match e.kind() {
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted => Ok(None),
                _ => Err(e),
            };
        }
        let mut interface = from.sin6_scope_id;
        let mut hop_limit = None;
        unsafe {
            let mut cmsg = libc::CMSG_FIRSTHDR(&msg);
            while !cmsg.is_null() {
                let c = &*cmsg;
                if c.cmsg_level == libc::IPPROTO_IPV6 && c.cmsg_type == libc::IPV6_PKTINFO {
                    let info = std::ptr::read_unaligned(libc::CMSG_DATA(cmsg) as *const libc::in6_pktinfo);
                    interface = info.ipi6_ifindex;
                } else if c.cmsg_level == libc::IPPROTO_IPV6 && c.cmsg_type == libc::IPV6_HOPLIMIT {
                    hop_limit = Some(std::ptr::read_unaligned(libc::CMSG_DATA(cmsg) as *const libc::c_int));
                }
                cmsg = libc::CMSG_NXTHDR(&msg, cmsg);
            }
        }
        Ok(Some(Received { from: Ipv6Addr::from(from.sin6_addr.s6_addr), interface, hop_limit, len: n as usize }))
    }

    /// Asks the routers of an interface to advertise now (to ff02::2).
    pub fn solicit(&self, interface: u32) -> io::Result<()> {
        // Type 133, code 0, checksum (filled by the kernel), reserved.
        let message = [133u8, 0, 0, 0, 0, 0, 0, 0];
        let mut to: libc::sockaddr_in6 = unsafe { zeroed() };
        to.sin6_family = libc::AF_INET6 as libc::sa_family_t;
        to.sin6_addr.s6_addr = "ff02::2".parse::<Ipv6Addr>().unwrap().octets();
        to.sin6_scope_id = interface;
        set(self.fd, libc::IPPROTO_IPV6, libc::IPV6_MULTICAST_IF, &(interface as libc::c_int))?;
        check(unsafe {
            libc::sendto(
                self.fd,
                message.as_ptr() as *const libc::c_void,
                message.len(),
                0,
                &to as *const _ as *const libc::sockaddr,
                size_of::<libc::sockaddr_in6>() as libc::socklen_t,
            ) as libc::c_int
        })
        .map(|_| ())
    }
}

impl Drop for Icmp {
    fn drop(&mut self) {
        unsafe { libc::close(self.fd) };
    }
}

/// The interfaces of the local network: up, with an IPv6 link-local address, not a loopback nor a
/// virtual one (Docker, VPN, Thread's own).
pub fn interfaces(only: &[String]) -> Vec<(u32, String)> {
    let mut found = vec![];
    let mut list: *mut libc::ifaddrs = std::ptr::null_mut();
    if unsafe { libc::getifaddrs(&mut list) } != 0 {
        return found;
    }
    let mut at = list;
    while !at.is_null() {
        let a = unsafe { &*at };
        at = a.ifa_next;
        if a.ifa_addr.is_null() || unsafe { (*a.ifa_addr).sa_family } as libc::c_int != libc::AF_INET6 {
            continue;
        }
        let address = unsafe { &*(a.ifa_addr as *const libc::sockaddr_in6) };
        let ip = Ipv6Addr::from(address.sin6_addr.s6_addr);
        let name = unsafe { CStr::from_ptr(a.ifa_name) }.to_string_lossy().into_owned();
        let up = a.ifa_flags & libc::IFF_UP as libc::c_uint != 0 && a.ifa_flags & libc::IFF_LOOPBACK as libc::c_uint == 0;
        if up && (ip.segments()[0] & 0xffc0) == 0xfe80 && local_network(&name, only) {
            let index = unsafe { libc::if_nametoindex(a.ifa_name) };
            if index != 0 && !found.iter().any(|(i, _)| *i == index) {
                found.push((index, name));
            }
        }
    }
    unsafe { libc::freeifaddrs(list) };
    found
}

/// The name of an interface, as Breezone shows it.
pub fn name_of(index: u32) -> Option<String> {
    let mut buf = [0 as libc::c_char; libc::IF_NAMESIZE];
    let p = unsafe { libc::if_indextoname(index, buf.as_mut_ptr()) };
    (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
}

pub fn local_network(name: &str, only: &[String]) -> bool {
    if !only.is_empty() {
        return only.iter().any(|o| o == name);
    }
    const VIRTUAL: [&str; 14] = ["lo", "docker", "veth", "br-", "virbr", "tun", "tap", "wg", "tailscale", "zt", "wpan", "utun", "cali", "flannel"];
    !VIRTUAL.iter().any(|v| name.starts_with(v))
}

/// Routes through rtnetlink.
pub struct Netlink {
    fd: libc::c_int,
    seq: u32,
}

const RTA_DST: u16 = 1;
const RTA_OIF: u16 = 4;
const RTA_GATEWAY: u16 = 5;
const RTA_PRIORITY: u16 = 6;

fn attribute(buf: &mut Vec<u8>, kind: u16, value: &[u8]) {
    let len = 4 + value.len();
    buf.extend_from_slice(&(len as u16).to_ne_bytes());
    buf.extend_from_slice(&kind.to_ne_bytes());
    buf.extend_from_slice(value);
    buf.resize(buf.len().next_multiple_of(4), 0);
}

/// An RTM_NEWROUTE or RTM_DELROUTE message for `prefix/len` via `gateway` on `interface`.
pub fn route_message(kind: u16, flags: u16, seq: u32, prefix: Ipv6Addr, len: u8, gateway: Ipv6Addr, interface: u32) -> Vec<u8> {
    let mut m = vec![0u8; 16];
    // struct rtmsg: family, dst_len, src_len, tos, table, protocol, scope, type, flags.
    m.extend_from_slice(&[libc::AF_INET6 as u8, len, 0, 0, libc::RT_TABLE_MAIN, libc::RTPROT_STATIC, libc::RT_SCOPE_UNIVERSE, libc::RTN_UNICAST]);
    m.extend_from_slice(&0u32.to_ne_bytes());
    attribute(&mut m, RTA_DST, &prefix.octets());
    attribute(&mut m, RTA_GATEWAY, &gateway.octets());
    attribute(&mut m, RTA_OIF, &interface.to_ne_bytes());
    attribute(&mut m, RTA_PRIORITY, &METRIC.to_ne_bytes());
    let total = m.len() as u32;
    m[0..4].copy_from_slice(&total.to_ne_bytes());
    m[4..6].copy_from_slice(&kind.to_ne_bytes());
    m[6..8].copy_from_slice(&(flags | libc::NLM_F_REQUEST as u16 | libc::NLM_F_ACK as u16).to_ne_bytes());
    m[8..12].copy_from_slice(&seq.to_ne_bytes());
    m
}

impl Netlink {
    pub fn open() -> io::Result<Netlink> {
        let fd = check(unsafe { libc::socket(libc::AF_NETLINK, libc::SOCK_RAW | libc::SOCK_CLOEXEC, libc::NETLINK_ROUTE) })?;
        let timeout = timeval(Duration::from_secs(2));
        let netlink = Netlink { fd, seq: 0 };
        set(fd, libc::SOL_SOCKET, libc::SO_RCVTIMEO, &timeout)?;
        Ok(netlink)
    }

    pub fn set(&mut self, prefix: Ipv6Addr, len: u8, gateway: Ipv6Addr, interface: u32) -> io::Result<()> {
        let flags = (libc::NLM_F_CREATE | libc::NLM_F_REPLACE) as u16;
        self.send(libc::RTM_NEWROUTE, flags, prefix, len, gateway, interface)
    }

    pub fn remove(&mut self, prefix: Ipv6Addr, len: u8, gateway: Ipv6Addr, interface: u32) -> io::Result<()> {
        match self.send(libc::RTM_DELROUTE, 0, prefix, len, gateway, interface) {
            // Already gone (the interface went down with it).
            Err(e) if e.raw_os_error() == Some(libc::ESRCH) => Ok(()),
            r => r,
        }
    }

    fn send(&mut self, kind: u16, flags: u16, prefix: Ipv6Addr, len: u8, gateway: Ipv6Addr, interface: u32) -> io::Result<()> {
        self.seq = self.seq.wrapping_add(1);
        let m = route_message(kind, flags, self.seq, prefix, len, gateway, interface);
        let mut to: libc::sockaddr_nl = unsafe { zeroed() };
        to.nl_family = libc::AF_NETLINK as libc::sa_family_t;
        check(unsafe {
            libc::sendto(self.fd, m.as_ptr() as *const libc::c_void, m.len(), 0, &to as *const _ as *const libc::sockaddr, size_of::<libc::sockaddr_nl>() as u32) as libc::c_int
        })?;
        let mut answer = [0u8; 1024];
        loop {
            let n = unsafe { libc::recv(self.fd, answer.as_mut_ptr() as *mut libc::c_void, answer.len(), 0) };
            if n < 0 {
                return Err(io::Error::last_os_error());
            }
            if let Some(result) = ack(&answer[..n as usize], self.seq) {
                return result;
            }
        }
    }
}

/// The acknowledgement of request `seq` in a netlink answer, if it is there.
pub fn ack(answer: &[u8], seq: u32) -> Option<io::Result<()>> {
    let mut rest = answer;
    while rest.len() >= 16 {
        let len = u32::from_ne_bytes(rest[0..4].try_into().unwrap()) as usize;
        let kind = u16::from_ne_bytes(rest[4..6].try_into().unwrap());
        let got = u32::from_ne_bytes(rest[8..12].try_into().unwrap());
        if len < 16 || len > rest.len() {
            return None;
        }
        if kind == libc::NLMSG_ERROR as u16 && got == seq && len >= 20 {
            let code = i32::from_ne_bytes(rest[16..20].try_into().unwrap());
            return Some(if code == 0 { Ok(()) } else { Err(io::Error::from_raw_os_error(-code)) });
        }
        rest = &rest[len.next_multiple_of(4).min(rest.len())..];
    }
    None
}

impl Drop for Netlink {
    fn drop(&mut self) {
        unsafe { libc::close(self.fd) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_message_holds_the_prefix_the_router_and_our_metric() {
        let m = route_message(libc::RTM_NEWROUTE, 0, 7, "fd12::".parse().unwrap(), 64, "fe80::1".parse().unwrap(), 3);
        assert_eq!(u32::from_ne_bytes(m[0..4].try_into().unwrap()) as usize, m.len());
        assert_eq!(m.len(), 16 + 12 + 20 + 20 + 8 + 8);
        assert_eq!((m[16], m[17]), (libc::AF_INET6 as u8, 64));
        let dst = &m[28..48];
        assert_eq!(u16::from_ne_bytes([dst[2], dst[3]]), RTA_DST);
        assert_eq!(&dst[4..], &"fd12::".parse::<Ipv6Addr>().unwrap().octets());
        assert_eq!(&m[m.len() - 4..], &METRIC.to_ne_bytes());
    }

    #[test]
    fn the_answer_to_our_request_is_found() {
        let error = |seq: u32, code: i32| {
            let mut m = vec![0u8; 36];
            m[0..4].copy_from_slice(&36u32.to_ne_bytes());
            m[4..6].copy_from_slice(&(libc::NLMSG_ERROR as u16).to_ne_bytes());
            m[8..12].copy_from_slice(&seq.to_ne_bytes());
            m[16..20].copy_from_slice(&code.to_ne_bytes());
            m
        };
        assert!(matches!(ack(&error(4, 0), 4), Some(Ok(()))));
        let mut both = error(3, 0);
        both.extend(error(4, -libc::EPERM));
        assert_eq!(ack(&both, 4).unwrap().unwrap_err().raw_os_error(), Some(libc::EPERM));
        assert!(ack(&error(3, 0), 4).is_none());
        assert!(ack(&[1, 2, 3], 4).is_none());
    }

    #[test]
    fn virtual_interfaces_are_left_aside() {
        for name in ["eth0", "ovs_eth0", "bond0", "enp3s0"] {
            assert!(local_network(name, &[]), "{name}");
        }
        for name in ["lo", "docker0", "veth12ab", "br-3f2a", "tun0", "wpan0", "tailscale0"] {
            assert!(!local_network(name, &[]), "{name}");
        }
        assert!(local_network("docker0", &["docker0".into()]));
        assert!(!local_network("eth0", &["ovs_eth0".into()]));
    }
}
