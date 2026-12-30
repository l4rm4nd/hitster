use std::{
    collections::HashMap,
    hash::{BuildHasher, RandomState},
    net::{IpAddr, Ipv6Addr},
    sync::Mutex,
    time::{Duration, Instant},
};

const WINDOW: Duration = Duration::from_mins(15);
/// failed logins for the same account from the same address
const MAX_PER_ADDRESS: usize = 10;
/// failed logins for the same account from anywhere, in case somebody uses lots of addresses
const MAX_PER_ACCOUNT: usize = 100;

/// the address is missing for the attempts from anywhere. Names are hashed to keep the entries small.
type Key = (Option<IpAddr>, u64);

/// slows down guessing passwords
#[derive(Default)]
pub struct LoginLimiter {
    hasher: RandomState,
    attempts: Mutex<HashMap<Key, Vec<Instant>>>,
}

impl LoginLimiter {
    fn keys(&self, address: IpAddr, username: &str) -> [(Key, usize); 2] {
        // a single IPv6 user usually owns an entire /64 network
        let address = match address.to_canonical() {
            IpAddr::V6(ip) => Ipv6Addr::from_bits(ip.to_bits() & (u128::MAX << 64)).into(),
            ip => ip,
        };
        let name = self.hasher.hash_one(username);

        [
            ((Some(address), name), MAX_PER_ADDRESS),
            ((None, name), MAX_PER_ACCOUNT),
        ]
    }

    /// Register an attempt and tell whether it is allowed. Attempts count before the password is
    /// checked, otherwise simultaneous requests could exceed the limit.
    pub fn try_attempt(&self, address: IpAddr, username: &str) -> bool {
        self.try_attempt_at(address, username, Instant::now())
    }

    fn try_attempt_at(&self, address: IpAddr, username: &str, now: Instant) -> bool {
        let keys = self.keys(address, username);
        let mut attempts = self.attempts.lock().unwrap();

        attempts.retain(|_, times| {
            times.retain(|time| now.duration_since(*time) < WINDOW);
            !times.is_empty()
        });

        if keys
            .iter()
            .any(|(key, max)| attempts.get(key).is_some_and(|times| times.len() >= *max))
        {
            return false;
        }

        for (key, _) in keys {
            attempts.entry(key).or_default().push(now);
        }

        true
    }

    /// the password was correct, so forget the attempts from this address
    pub fn succeeded(&self, address: IpAddr, username: &str) {
        let [(from_address, _), (from_anywhere, _)] = self.keys(address, username);
        let mut attempts = self.attempts.lock().unwrap();

        let own = attempts.remove(&from_address).unwrap_or_default();

        if let Some(times) = attempts.get_mut(&from_anywhere) {
            for time in own {
                if let Some(i) = times.iter().position(|t| *t == time) {
                    times.remove(i);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    #[test]
    fn blocks_an_address_until_the_window_is_over() {
        let limiter = LoginLimiter::default();
        let now = Instant::now();

        for _ in 0..MAX_PER_ADDRESS {
            assert!(limiter.try_attempt_at(ip("10.0.0.1"), "admin", now));
        }

        assert!(!limiter.try_attempt_at(ip("10.0.0.1"), "admin", now));
        assert!(limiter.try_attempt_at(ip("10.0.0.2"), "admin", now));
        assert!(limiter.try_attempt_at(ip("10.0.0.1"), "somebody", now));
        assert!(limiter.try_attempt_at(ip("10.0.0.1"), "admin", now + WINDOW));
    }

    #[test]
    fn blocks_an_account_attacked_from_many_addresses() {
        let limiter = LoginLimiter::default();
        let now = Instant::now();

        for i in 0..MAX_PER_ACCOUNT {
            assert!(limiter.try_attempt_at(ip(&format!("10.0.0.{i}")), "admin", now));
        }

        assert!(!limiter.try_attempt_at(ip("10.0.1.1"), "admin", now));
    }

    #[test]
    fn treats_an_ipv6_network_as_one_address() {
        let limiter = LoginLimiter::default();
        let now = Instant::now();

        for i in 0..MAX_PER_ADDRESS {
            assert!(limiter.try_attempt_at(ip(&format!("2001:db8::{i}")), "admin", now));
        }

        assert!(!limiter.try_attempt_at(ip("2001:db8::ffff"), "admin", now));
        assert!(limiter.try_attempt_at(ip("2001:db8:0:1::1"), "admin", now));
    }

    #[test]
    fn forgets_attempts_after_a_successful_login() {
        let limiter = LoginLimiter::default();

        for _ in 0..MAX_PER_ACCOUNT * 2 {
            assert!(limiter.try_attempt(ip("10.0.0.1"), "admin"));
            limiter.succeeded(ip("10.0.0.1"), "admin");
        }
    }
}
