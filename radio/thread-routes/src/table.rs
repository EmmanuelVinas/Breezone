//! The routes heard, by prefix: each border router that offers one, until its lifetime ends. Of
//! several routers offering the same prefix (two HomePods), one is chosen: the most preferred,
//! then the one heard last, and it is kept until it falls silent or a preferred one shows up.

use crate::ra::RouteInfo;
use std::collections::BTreeMap;
use std::net::Ipv6Addr;

pub type Prefix = (Ipv6Addr, u8);

/// A border router offering a prefix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer {
    pub router: Ipv6Addr,
    pub interface: u32,
    pub preference: i8,
    /// Seconds since the start, `None` for ever.
    pub until: Option<u64>,
    pub heard: u64,
}

/// What to change in the routes of the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Set(Prefix, Offer),
    Remove(Prefix, Offer),
}

#[derive(Default)]
pub struct Table {
    offers: BTreeMap<Prefix, Vec<Offer>>,
    installed: BTreeMap<Prefix, Offer>,
}

impl Table {
    /// A route heard from `router` on `interface` at `now`.
    pub fn hear(&mut self, route: &RouteInfo, router: Ipv6Addr, interface: u32, now: u64) {
        let key = (route.prefix, route.len);
        let offers = self.offers.entry(key).or_default();
        offers.retain(|o| (o.router, o.interface) != (router, interface));
        if route.lifetime != 0 {
            let until = (route.lifetime != u32::MAX).then(|| now + u64::from(route.lifetime));
            offers.push(Offer { router, interface, preference: route.preference, until, heard: now });
        }
        if offers.is_empty() {
            self.offers.remove(&key);
        }
    }

    /// The changes that bring the host's routes to what is heard at `now`, taken as done.
    pub fn changes(&mut self, now: u64) -> Vec<Change> {
        for offers in self.offers.values_mut() {
            offers.retain(|o| o.until.is_none_or(|t| t > now));
        }
        self.offers.retain(|_, o| !o.is_empty());
        // The router in use is kept while it offers the prefix and none is preferred to it: two
        // routers advertising in turn never make the route flip at each advertisement.
        let wanted: BTreeMap<Prefix, Offer> = self
            .offers
            .iter()
            .filter_map(|(k, offers)| {
                let best = offers.iter().max_by_key(|o| (o.preference, o.heard, o.router))?;
                let kept = self.installed.get(k).and_then(|i| offers.iter().find(|o| (o.router, o.interface) == (i.router, i.interface)));
                Some((*k, *kept.filter(|o| o.preference >= best.preference).unwrap_or(best)))
            })
            .collect();
        let mut changes = vec![];
        for (key, old) in &self.installed {
            match wanted.get(key) {
                None => changes.push(Change::Remove(*key, *old)),
                // Another router: the new route replaces it (same prefix, same metric).
                Some(new) if (new.router, new.interface) != (old.router, old.interface) => changes.push(Change::Set(*key, *new)),
                Some(_) => {}
            }
        }
        for (key, new) in &wanted {
            if !self.installed.contains_key(key) {
                changes.push(Change::Set(*key, *new));
            }
        }
        self.installed = wanted;
        changes
    }

    /// Forget a route that could not be set, to try again at the next advertisement.
    pub fn failed(&mut self, prefix: &Prefix) {
        self.installed.remove(prefix);
    }

    pub fn installed(&self) -> impl Iterator<Item = (&Prefix, &Offer)> {
        self.installed.iter()
    }

    /// Everything to remove on the way out.
    pub fn drain(&mut self) -> Vec<Change> {
        std::mem::take(&mut self.installed).into_iter().map(|(k, o)| Change::Remove(k, o)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route(prefix: &str, preference: i8, lifetime: u32) -> RouteInfo {
        RouteInfo { prefix: prefix.parse().unwrap(), len: 64, preference, lifetime }
    }

    fn ip(s: &str) -> Ipv6Addr {
        s.parse().unwrap()
    }

    #[test]
    fn a_route_is_set_kept_then_removed_when_its_lifetime_ends() {
        let mut t = Table::default();
        t.hear(&route("fd12::", 0, 1800), ip("fe80::1"), 2, 0);
        let set = t.changes(0);
        assert!(matches!(&set[..], [Change::Set((p, 64), o)] if *p == ip("fd12::") && o.router == ip("fe80::1") && o.interface == 2), "{set:?}");
        // Heard again: nothing to do.
        t.hear(&route("fd12::", 0, 1800), ip("fe80::1"), 2, 600);
        assert!(t.changes(600).is_empty());
        // Silent past its lifetime: removed.
        assert!(t.changes(2399).is_empty());
        assert!(matches!(&t.changes(2400)[..], [Change::Remove(..)]));
        assert_eq!(t.installed().count(), 0);
    }

    #[test]
    fn a_withdrawn_route_goes_at_once() {
        let mut t = Table::default();
        t.hear(&route("fd12::", 0, u32::MAX), ip("fe80::1"), 2, 0);
        t.changes(0);
        assert!(t.changes(u64::MAX / 2).is_empty(), "for ever");
        t.hear(&route("fd12::", 0, 0), ip("fe80::1"), 2, 10);
        assert!(matches!(&t.changes(10)[..], [Change::Remove(..)]));
    }

    #[test]
    fn of_two_routers_the_preferred_then_the_last_heard_and_the_other_takes_over() {
        let mut t = Table::default();
        t.hear(&route("fd12::", 0, 600), ip("fe80::1"), 2, 0);
        t.hear(&route("fd12::", 0, 1800), ip("fe80::2"), 2, 5);
        let first = t.changes(5);
        assert!(matches!(&first[..], [Change::Set(_, o)] if o.router == ip("fe80::2")), "{first:?}");
        t.hear(&route("fd12::", 1, 600), ip("fe80::1"), 2, 10);
        assert!(matches!(&t.changes(10)[..], [Change::Set(_, o)] if o.router == ip("fe80::1")));
        // The preferred one falls silent: the other takes over, no route is lost meanwhile.
        assert!(matches!(&t.changes(610)[..], [Change::Set(_, o)] if o.router == ip("fe80::2")));
        assert!(matches!(&t.changes(1805)[..], [Change::Remove(..)]));
    }

    #[test]
    fn two_routers_advertising_in_turn_do_not_make_the_route_flip() {
        let mut t = Table::default();
        t.hear(&route("fd12::", 0, 1800), ip("fe80::1"), 2, 0);
        assert_eq!(t.changes(0).len(), 1);
        for now in (10..1000).step_by(20) {
            t.hear(&route("fd12::", 0, 1800), ip("fe80::2"), 2, now);
            t.hear(&route("fd12::", 0, 1800), ip("fe80::1"), 2, now + 10);
            assert!(t.changes(now + 10).is_empty(), "at {now}");
        }
        assert_eq!(t.installed().next().unwrap().1.router, ip("fe80::1"));
    }

    #[test]
    fn a_failed_route_is_tried_again_and_everything_goes_on_the_way_out() {
        let mut t = Table::default();
        t.hear(&route("fd12::", 0, 600), ip("fe80::1"), 2, 0);
        t.hear(&route("fd34::", 0, 600), ip("fe80::1"), 2, 0);
        assert_eq!(t.changes(0).len(), 2);
        t.failed(&(ip("fd12::"), 64));
        assert!(matches!(&t.changes(1)[..], [Change::Set((p, _), _)] if *p == ip("fd12::")));
        assert_eq!(t.drain().len(), 2);
        assert!(t.changes(2).len() == 2, "set again when still heard");
    }
}
