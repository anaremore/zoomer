//! Limits on how much one address or one connection may ask for.

use std::{
    collections::HashMap,
    net::{IpAddr, Ipv6Addr},
    sync::{Arc, Mutex},
    time::Instant,
};

/// Lets through `rate` things per second on average, and `burst` at once.
pub struct Bucket {
    rate: f64,
    burst: f64,
    left: f64,
    at: Instant,
}

impl Bucket {
    pub fn new(rate: f64, burst: f64, now: Instant) -> Self {
        Self { rate, burst, left: burst, at: now }
    }

    fn refill(&mut self, now: Instant) {
        let passed = now.saturating_duration_since(self.at).as_secs_f64();
        self.left = (self.left + passed * self.rate).min(self.burst);
        self.at = now;
    }

    pub fn take(&mut self, now: Instant) -> bool {
        self.refill(now);
        let ok = self.left >= 1.0;
        if ok {
            self.left -= 1.0;
        }
        ok
    }
}

struct Usage {
    open: usize,
    attempts: Bucket,
    /// Wrong passwords.
    guesses: Bucket,
}

impl Usage {
    fn new(now: Instant) -> Self {
        Self {
            open: 0,
            attempts: Bucket::new(0.5, 40.0, now),
            // Ten right away, then one a minute.
            guesses: Bucket::new(1.0 / 60.0, 10.0, now),
        }
    }

    /// Nothing to remember about this address.
    fn is_fresh(&mut self, now: Instant) -> bool {
        self.attempts.refill(now);
        self.guesses.refill(now);
        self.open == 0
            && self.attempts.left >= self.attempts.burst
            && self.guesses.left >= self.guesses.burst
    }
}

/// Counts connections and connection attempts per address.
#[derive(Default)]
pub struct Addresses(Mutex<HashMap<IpAddr, Usage>>);

/// Held while the connection is open.
pub struct Permit(Arc<Addresses>, IpAddr);

impl Addresses {
    /// None if this address has too many connections or keeps trying. The
    /// second limit also makes guessing room codes hopeless.
    pub fn admit(self: &Arc<Self>, address: IpAddr, most: usize, now: Instant) -> Option<Permit> {
        let address = network(address);
        let mut map = self.0.lock().unwrap();
        if map.len() > 5000 {
            map.retain(|_, u| !u.is_fresh(now));
        }
        let usage = map.entry(address).or_insert_with(|| Usage::new(now));
        if usage.open >= most || !usage.attempts.take(now) {
            return None;
        }
        usage.open += 1;
        Some(Permit(self.clone(), address))
    }

    /// Whether to look at another password from here at all.
    pub fn may_guess(&self, address: IpAddr, now: Instant) -> bool {
        let mut map = self.0.lock().unwrap();
        map.get_mut(&network(address)).is_none_or(|u| {
            u.guesses.refill(now);
            u.guesses.left >= 1.0
        })
    }

    pub fn wrong_guess(&self, address: IpAddr, now: Instant) {
        let mut map = self.0.lock().unwrap();
        map.entry(network(address)).or_insert_with(|| Usage::new(now)).guesses.take(now);
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        if let Some(usage) = self.0.0.lock().unwrap().get_mut(&self.1) {
            usage.open -= 1;
        }
    }
}

/// Where Cloudflare's machines connect from: address and length of the prefix.
/// From https://www.cloudflare.com/ips/ in December 2026.
const CLOUDFLARE_V4: [([u8; 4], u32); 15] = [
    ([173, 245, 48, 0], 20),
    ([103, 21, 244, 0], 22),
    ([103, 22, 200, 0], 22),
    ([103, 31, 4, 0], 22),
    ([141, 101, 64, 0], 18),
    ([108, 162, 192, 0], 18),
    ([190, 93, 240, 0], 20),
    ([188, 114, 96, 0], 20),
    ([197, 234, 240, 0], 22),
    ([198, 41, 128, 0], 17),
    ([162, 158, 0, 0], 15),
    ([104, 16, 0, 0], 13),
    ([104, 24, 0, 0], 14),
    ([172, 64, 0, 0], 13),
    ([131, 0, 72, 0], 22),
];
/// The first 32 bits of the address, and how many of them count.
const CLOUDFLARE_V6: [(u32, u32); 7] = [
    (0x2400_cb00, 32),
    (0x2606_4700, 32),
    (0x2803_f800, 32),
    (0x2405_b500, 32),
    (0x2405_8100, 32),
    (0x2a06_98c0, 29),
    (0x2c0f_f248, 32),
];

pub fn is_cloudflare(address: IpAddr) -> bool {
    let within = |a: u32, prefix: u32, length: u32| (a ^ prefix) >> (32 - length) == 0;
    match address.to_canonical() {
        IpAddr::V4(a) => {
            let a = u32::from(a);
            CLOUDFLARE_V4.iter().any(|&(p, length)| within(a, u32::from_be_bytes(p), length))
        }
        IpAddr::V6(a) => {
            let a = (u128::from(a) >> 96) as u32;
            CLOUDFLARE_V6.iter().any(|&(p, length)| within(a, p, length))
        }
    }
}

/// One household has a whole /64 of IPv6 addresses, so count it as one.
fn network(address: IpAddr) -> IpAddr {
    match address.to_canonical() {
        IpAddr::V6(v6) => {
            let s = v6.segments();
            Ipv6Addr::new(s[0], s[1], s[2], s[3], 0, 0, 0, 0).into()
        }
        v4 => v4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn addresses_are_limited_and_recover() {
        let addresses = Arc::new(Addresses::default());
        let now = Instant::now();
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        let held: Vec<_> =
            (0..3).map(|i| addresses.admit(ip(&format!("2001:db8::{i}")), 3, now).unwrap()).collect();
        assert!(addresses.admit(ip("2001:db8::99"), 3, now).is_none());
        assert!(addresses.admit(ip("192.0.2.1"), 3, now).is_some());
        drop(held);
        assert!(addresses.admit(ip("2001:db8::99"), 3, now).is_some());

        let tries = (0..100).filter(|_| addresses.admit(ip("192.0.2.9"), 3, now).is_some()).count();
        assert_eq!(tries, 40);
        let later = now + Duration::from_secs(10);
        assert!(addresses.admit(ip("192.0.2.9"), 3, later).is_some());

        let guesses = (0..100).filter(|_| {
            let may = addresses.may_guess(ip("192.0.2.9"), now);
            addresses.wrong_guess(ip("192.0.2.9"), now);
            may
        });
        assert_eq!(guesses.count(), 10);
        assert!(addresses.may_guess(ip("192.0.2.10"), now));
        assert!(!addresses.may_guess(ip("192.0.2.9"), now + Duration::from_secs(50)));
        assert!(addresses.may_guess(ip("192.0.2.9"), now + Duration::from_secs(70)));
    }

    #[test]
    fn cloudflare_is_recognized() {
        for (address, is) in [
            ("172.64.0.1", true), ("172.71.255.255", true), ("172.72.0.0", false),
            ("104.16.0.0", true), ("104.28.0.0", false), ("::ffff:104.17.1.1", true),
            ("2606:4700::1", true), ("2606:4701::1", false), ("2a06:98c7::1", true),
            ("2a06:98c8::1", false), ("172.18.0.2", false), ("127.0.0.1", false), ("::1", false),
        ] {
            assert_eq!(is_cloudflare(address.parse().unwrap()), is, "{address}");
        }
    }
}
