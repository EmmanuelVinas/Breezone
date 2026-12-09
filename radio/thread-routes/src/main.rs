//! thread-routes: the routes from this host to the Thread networks of its local network.
//!
//! A Thread border router (HomePod, Apple TV, Nest Hub, a coordinator in border router mode…)
//! announces the prefix of its Thread network in its router advertisements (route information
//! option). Some kernels never take it: those built without `CONFIG_IPV6_ROUTE_INFO`, as on many
//! NAS, or hosts where `accept_ra_rt_info_max_plen` is 0. Matter devices on Thread then stay out
//! of reach. This listens to the advertisements and keeps those routes itself, with their
//! lifetimes, beside the kernel's own (another metric). It runs on the host's network with
//! `NET_ADMIN` and `NET_RAW`, and writes what it holds where Breezone reads it.

// Only the tests use them away from Linux.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod ra;
#[cfg(target_os = "linux")]
mod sys;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod table;

use std::net::Ipv6Addr;
use std::path::Path;

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
/// What Breezone reads: one line per route, `prefix/len router interface seconds-left` (`-` for
/// ever).
fn report(routes: &[(table::Prefix, table::Offer, String)], now: u64) -> String {
    let mut text = String::new();
    for ((prefix, len), offer, interface) in routes {
        let left = offer.until.map(|t| t.saturating_sub(now).to_string()).unwrap_or_else(|| "-".into());
        text.push_str(&format!("{prefix}/{len} {} {interface} {left}\n", offer.router));
    }
    text
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
/// Written apart then renamed: Breezone never reads half of it.
fn write_whole(path: &Path, text: &str) {
    let partial = path.with_extension("new");
    if let Err(e) = std::fs::write(&partial, text).and_then(|()| std::fs::rename(&partial, path)) {
        eprintln!("thread-routes: cannot write {}: {e}", path.display());
    }
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
/// An advertisement neighbour discovery accepts: from a link-local address, never forwarded.
fn genuine(from: Ipv6Addr, hop_limit: Option<i32>) -> bool {
    (from.segments()[0] & 0xffc0) == 0xfe80 && hop_limit.is_none_or(|h| h == 255)
}

#[cfg(target_os = "linux")]
fn main() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    static STOP: AtomicBool = AtomicBool::new(false);
    extern "C" fn stop(_: libc::c_int) {
        STOP.store(true, Ordering::SeqCst);
    }
    unsafe {
        libc::signal(libc::SIGTERM, stop as *const () as libc::sighandler_t);
        libc::signal(libc::SIGINT, stop as *const () as libc::sighandler_t);
    }

    let folder = std::path::PathBuf::from(std::env::var("THREAD_SETUP").unwrap_or_else(|_| "/app/setup/thread".into()));
    let only: Vec<String> = std::env::var("THREAD_INTERFACES").unwrap_or_default().split(',').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect();
    if let Err(e) = std::fs::create_dir_all(&folder) {
        eprintln!("thread-routes: cannot create {}: {e}", folder.display());
    }
    let icmp = match sys::Icmp::open(Duration::from_secs(2)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("thread-routes: cannot listen to router advertisements ({e}): the host network and NET_RAW are needed.");
            std::process::exit(1);
        }
    };
    let mut netlink = match sys::Netlink::open() {
        Ok(n) => n,
        Err(e) => {
            eprintln!("thread-routes: cannot reach the routing table ({e}).");
            std::process::exit(1);
        }
    };
    write_whole(&folder.join("routes"), "");
    write_whole(&folder.join("ready"), "");
    println!("thread-routes: listening to router advertisements.");

    let start = Instant::now();
    let mut table = table::Table::default();
    let mut buf = [0u8; 1500];
    let mut solicited: Option<Instant> = None;
    let mut sent = false;
    let mut written = String::new();
    let mut last_write = Instant::now();
    while !STOP.load(Ordering::SeqCst) {
        // At once, then every few minutes: routers answer a solicitation without waiting their
        // turn. Until one goes out (no interface yet, a link-local address still being checked
        // at boot), it is tried again within seconds.
        if solicited.is_none_or(|t| t.elapsed() >= Duration::from_secs(if sent { 300 } else { 10 })) {
            sent = false;
            for (index, name) in sys::interfaces(&only) {
                match icmp.solicit(index) {
                    Ok(()) => sent = true,
                    Err(e) => eprintln!("thread-routes: no solicitation on {name} yet: {e}"),
                }
            }
            solicited = Some(Instant::now());
        }
        let now = start.elapsed().as_secs();
        match icmp.receive(&mut buf) {
            Ok(Some(got)) if genuine(got.from, got.hop_limit) && sys::name_of(got.interface).is_some_and(|n| sys::local_network(&n, &only)) => {
                for route in ra::routes(&buf[..got.len]).iter().filter(|r| ra::acceptable(r)) {
                    table.hear(route, got.from, got.interface, now);
                }
            }
            Ok(_) => {}
            Err(e) => {
                eprintln!("thread-routes: {e}");
                std::thread::sleep(Duration::from_secs(1));
            }
        }
        apply(&mut table, &mut netlink, now);
        let routes: Vec<_> = table.installed().map(|(k, o)| (*k, *o, sys::name_of(o.interface).unwrap_or_else(|| o.interface.to_string()))).collect();
        let text = report(&routes, now);
        // Rewritten when a route changes, and each minute for the seconds left.
        let routes_only = |t: &str| t.lines().map(|l| l.rsplit_once(' ').map(|x| x.0).unwrap_or_default().to_string()).collect::<Vec<_>>();
        if routes_only(&text) != routes_only(&written) || (!text.is_empty() && last_write.elapsed() >= Duration::from_secs(60)) {
            write_whole(&folder.join("routes"), &text);
            written = text;
            last_write = Instant::now();
        }
    }
    for change in table.drain() {
        if let table::Change::Remove((prefix, len), o) = change {
            let _ = netlink.remove(prefix, len, o.router, o.interface);
        }
    }
    write_whole(&folder.join("routes"), "");
    let _ = std::fs::remove_file(folder.join("ready"));
    println!("thread-routes: stopped, its routes removed.");
}

#[cfg(target_os = "linux")]
fn apply(table: &mut table::Table, netlink: &mut sys::Netlink, now: u64) {
    for change in table.changes(now) {
        match change {
            table::Change::Set((prefix, len), o) => match netlink.set(prefix, len, o.router, o.interface) {
                Ok(()) => println!("thread-routes: {prefix}/{len} via {} ({})", o.router, sys::name_of(o.interface).unwrap_or_default()),
                Err(e) => {
                    eprintln!("thread-routes: cannot set {prefix}/{len} via {}: {e}", o.router);
                    table.failed(&(prefix, len));
                }
            },
            table::Change::Remove((prefix, len), o) => {
                if let Err(e) = netlink.remove(prefix, len, o.router, o.interface) {
                    eprintln!("thread-routes: cannot remove {prefix}/{len}: {e}");
                } else {
                    println!("thread-routes: {prefix}/{len} removed");
                }
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("thread-routes runs on Linux only.");
    std::process::exit(1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_has_a_line_per_route() {
        let offer = |router: &str, until| table::Offer { router: router.parse().unwrap(), interface: 2, preference: 0, until, heard: 0 };
        let routes = vec![
            (("fd12::".parse().unwrap(), 64), offer("fe80::1", Some(1900)), "eth0".to_string()),
            (("fd34::".parse().unwrap(), 64), offer("fe80::2", None), "eth0".to_string()),
        ];
        assert_eq!(report(&routes, 100), "fd12::/64 fe80::1 eth0 1800\nfd34::/64 fe80::2 eth0 -\n");
        assert_eq!(report(&[], 0), "");
    }

    #[test]
    fn only_advertisements_from_the_link_are_believed() {
        assert!(genuine("fe80::1".parse().unwrap(), Some(255)));
        assert!(genuine("fe80::1".parse().unwrap(), None));
        assert!(!genuine("fe80::1".parse().unwrap(), Some(64)), "forwarded");
        assert!(!genuine("fd00::1".parse().unwrap(), Some(255)), "not link-local");
    }
}
