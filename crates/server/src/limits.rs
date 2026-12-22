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
            map.retain(|_, u| {
                u.attempts.refill(now);
                u.open > 0 || u.attempts.left < u.attempts.burst
            });
        }
        let usage = map
            .entry(address)
            .or_insert_with(|| Usage { open: 0, attempts: Bucket::new(0.5, 40.0, now) });
        if usage.open >= most || !usage.attempts.take(now) {
            return None;
        }
        usage.open += 1;
        Some(Permit(self.clone(), address))
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        if let Some(usage) = self.0.0.lock().unwrap().get_mut(&self.1) {
            usage.open -= 1;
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
    }
}
