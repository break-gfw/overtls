use crate::error::Result;
use socks5_impl::Address;
use std::{
    collections::VecDeque,
    net::SocketAddr,
    time::{Duration, Instant},
};

const CAPACITY: usize = 256;
const TTL: Duration = Duration::from_secs(60);
const INSERTS_PER_SECOND: usize = 128;

/// Owned by one tunnel. Keep one entry per destination, oldest request first.
/// Replies do not extend the lifetime or consume a multi-packet association.
pub(super) struct UdpRoutes {
    entries: VecDeque<(Instant, SocketAddr, Address)>,
    window: Instant,
    inserts: usize,
}

impl UdpRoutes {
    pub(super) fn new() -> Self {
        Self {
            entries: VecDeque::new(),
            window: Instant::now(),
            inserts: 0,
        }
    }

    fn expire(&mut self, now: Instant) {
        while self.entries.front().is_some_and(|(sent, ..)| now.duration_since(*sent) >= TTL) {
            self.entries.pop_front();
        }
    }

    pub(super) fn record(&mut self, dst: SocketAddr, src: Address, now: Instant) -> Result<()> {
        self.expire(now);
        if let Some(index) = self.entries.iter().position(|(_, addr, _)| *addr == dst) {
            self.entries.remove(index);
        } else {
            if now.duration_since(self.window) >= Duration::from_secs(1) {
                self.window = now;
                self.inserts = 0;
            }
            if self.inserts >= INSERTS_PER_SECOND {
                return Err("UDP destination creation rate exceeded".into());
            }
            self.inserts += 1;
            if self.entries.len() == CAPACITY {
                self.entries.pop_front();
            }
        }
        self.entries.push_back((now, dst, src));
        Ok(())
    }

    pub(super) fn source(&mut self, dst: SocketAddr, now: Instant) -> Option<&Address> {
        self.expire(now);
        self.entries.iter().rev().find(|(_, addr, _)| *addr == dst).map(|(_, _, src)| src)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn endpoint(port: usize) -> SocketAddr {
        SocketAddr::from(([8, 8, 8, 8], port as u16))
    }

    #[test]
    fn bounded_under_churn_and_expires() {
        let mut routes = UdpRoutes::new();
        let start = routes.window;
        let mut now = start;
        for i in 1..=CAPACITY * 8 {
            now = start + Duration::from_millis(10 * i as u64);
            routes.record(endpoint(i), endpoint(1).into(), now).unwrap();
            assert!(routes.entries.len() <= CAPACITY);
        }
        assert!(routes.source(endpoint(1), now).is_none());
        let last = endpoint(CAPACITY * 8);
        routes.record(last, endpoint(2).into(), now).unwrap();
        assert_eq!(routes.source(last, now), Some(&Address::from(endpoint(2))));
        assert!(routes.source(last, now + TTL).is_none());
        assert!(routes.entries.is_empty());
    }

    #[test]
    fn limits_new_destinations_only() {
        let mut routes = UdpRoutes::new();
        let now = routes.window;
        for i in 1..=INSERTS_PER_SECOND {
            routes.record(endpoint(i), endpoint(1).into(), now).unwrap();
        }
        routes.record(endpoint(1), endpoint(1).into(), now).unwrap();
        assert!(routes.record(endpoint(999), endpoint(1).into(), now).is_err());
    }
}
