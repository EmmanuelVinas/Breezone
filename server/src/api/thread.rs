//! The routes to Thread networks that the `thread` service of the radio image keeps on the host,
//! learnt from the border routers of the local network. It leaves them in a folder Breezone
//! shares with it: Breezone only reads them, to tell why a Thread device is out of reach.

use crate::auth::AdminUser;
use crate::AppState;
use axum::extract::State;
use axum::Json;
use serde::Serialize;
use std::net::Ipv6Addr;
use std::path::PathBuf;

fn folder() -> PathBuf {
    std::env::var_os("BREEZONE_THREAD_SETUP").map(PathBuf::from).unwrap_or_else(|| "/radio-setup/thread".into())
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Route {
    /// The Thread network, as `prefix/length`.
    prefix: String,
    /// The border router it goes through (its link-local address).
    router: String,
    interface: String,
    /// Seconds before it ends unless announced again; `None` for ever.
    expires_in: Option<u64>,
}

#[derive(Serialize)]
pub struct Thread {
    /// The service runs and shares its folder.
    available: bool,
    routes: Vec<Route>,
}

/// The routes of the file, a line each; a line that is not one is left out.
fn routes(text: &str) -> Vec<Route> {
    text.lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let (prefix, router, interface, left) = (words.next()?, words.next()?, words.next()?, words.next()?);
            if words.next().is_some() {
                return None;
            }
            let (address, len) = prefix.split_once('/')?;
            address.parse::<Ipv6Addr>().ok()?;
            (len.parse::<u8>().ok()? <= 128).then_some(())?;
            router.parse::<Ipv6Addr>().ok()?;
            let named = !interface.is_empty() && interface.len() <= 15 && interface.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
            named.then_some(())?;
            let expires_in = if left == "-" { None } else { Some(left.parse().ok()?) };
            Some(Route { prefix: prefix.to_string(), router: router.to_string(), interface: interface.to_string(), expires_in })
        })
        .collect()
}

pub async fn get(_admin: AdminUser, State(_): State<AppState>) -> Json<Thread> {
    let dir = folder();
    let available = dir.join("ready").exists();
    let routes = if available { std::fs::read_to_string(dir.join("routes")).map(|t| routes(&t)).unwrap_or_default() } else { vec![] };
    Json(Thread { available, routes })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_routes_are_read_line_by_line() {
        let found = routes("fd12:3456:789a:1::/64 fe80::1c2 eth0 1800\nfd34::/64 fe80::2 ovs_eth0 -\n");
        assert_eq!(
            found,
            vec![
                Route { prefix: "fd12:3456:789a:1::/64".into(), router: "fe80::1c2".into(), interface: "eth0".into(), expires_in: Some(1800) },
                Route { prefix: "fd34::/64".into(), router: "fe80::2".into(), interface: "ovs_eth0".into(), expires_in: None },
            ]
        );
    }

    #[test]
    fn a_line_that_is_not_a_route_is_left_out() {
        for bad in [
            "",
            "fd12::/64 fe80::1 eth0",
            "fd12::/64 fe80::1 eth0 10 more",
            "fd12:: fe80::1 eth0 10",
            "fd12::/200 fe80::1 eth0 10",
            "x/64 fe80::1 eth0 10",
            "fd12::/64 y eth0 10",
            "fd12::/64 fe80::1 <b> 10",
            "fd12::/64 fe80::1 eth0 soon",
        ] {
            assert!(routes(bad).is_empty(), "{bad:?}");
        }
    }
}
