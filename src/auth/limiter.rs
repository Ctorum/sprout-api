use crate::infra::schemas::AppError;
use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::net::{IpAddr, Ipv6Addr};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const MAX_KEYS: usize = 10_000;
const ADDRESS_FACTOR: u32 = 10;

type Key = (IpAddr, Option<u64>);

struct Window {
    started: Instant,
    count: u32,
}

pub struct Attempt {
    address: Key,
    account: Key,
}

pub struct LoginLimiter {
    max_attempts: u32,
    window: Duration,
    hasher: RandomState,
    windows: Mutex<HashMap<Key, Window>>,
}

impl LoginLimiter {
    pub fn new(max_attempts: u32, window: Duration) -> Self {
        Self {
            max_attempts,
            window,
            hasher: RandomState::new(),
            windows: Mutex::default(),
        }
    }

    pub fn attempt(&self, ip: IpAddr, email: &str) -> Result<Attempt, AppError> {
        self.attempt_at(ip, email, Instant::now())
    }

    pub fn succeeded(&self, attempt: Attempt) {
        let mut windows = self.lock();
        windows.remove(&attempt.account);
        if let Some(window) = windows.get_mut(&attempt.address) {
            window.count = window.count.saturating_sub(1);
        }
    }

    fn attempt_at(&self, ip: IpAddr, email: &str, now: Instant) -> Result<Attempt, AppError> {
        let network = network(ip);
        let attempt = Attempt {
            address: (network, None),
            account: (network, Some(self.hasher.hash_one(email))),
        };
        let limits = [
            (
                attempt.address,
                self.max_attempts.saturating_mul(ADDRESS_FACTOR),
            ),
            (attempt.account, self.max_attempts),
        ];
        let age = |window: &Window| now.saturating_duration_since(window.started);
        let mut windows = self.lock();

        let wait = limits
            .iter()
            .filter_map(|(key, limit)| {
                windows
                    .get(key)
                    .filter(|window| window.count >= *limit && age(window) < self.window)
                    .map(|window| self.window - age(window))
            })
            .max();
        if let Some(wait) = wait {
            return Err(AppError::TooManyRequests(
                wait.as_secs() + u64::from(wait.subsec_nanos() > 0),
            ));
        }

        for (key, _) in limits {
            if windows.len() >= MAX_KEYS && !windows.contains_key(&key) {
                windows.retain(|_, window| age(window) < self.window);
                if windows.len() >= MAX_KEYS {
                    let victim = windows
                        .iter()
                        .min_by_key(|(_, window)| (window.count, window.started))
                        .map(|(key, _)| *key);
                    victim.map(|key| windows.remove(&key));
                }
            }
            let window = windows.entry(key).or_insert(Window {
                started: now,
                count: 0,
            });
            if age(window) >= self.window {
                *window = Window {
                    started: now,
                    count: 0,
                };
            }
            window.count += 1;
        }
        Ok(attempt)
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<Key, Window>> {
        self.windows.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn network(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(v6) => Ipv6Addr::from_bits(v6.to_bits() & (u128::MAX << 64)).into(),
        v4 => v4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Duration = Duration::from_secs(60);

    fn ip(value: &str) -> IpAddr {
        value.parse().unwrap()
    }

    fn wait(result: Result<Attempt, AppError>) -> Option<u64> {
        match result {
            Err(AppError::TooManyRequests(seconds)) => Some(seconds),
            _ => None,
        }
    }

    #[test]
    fn rejected_attempts_do_not_extend_the_window() {
        let limiter = LoginLimiter::new(2, WINDOW);
        let start = Instant::now();
        let at = |seconds| {
            limiter.attempt_at(
                ip("10.0.0.1"),
                "a@x.io",
                start + Duration::from_secs(seconds),
            )
        };
        assert!(at(0).is_ok() && at(1).is_ok());
        assert_eq!(wait(at(2)), Some(58));
        assert_eq!(wait(at(59)), Some(1));
        assert!(at(60).is_ok());
    }

    #[test]
    fn ipv6_is_counted_per_64_prefix() {
        let limiter = LoginLimiter::new(1, WINDOW);
        let now = Instant::now();
        let at = |address| limiter.attempt_at(ip(address), "a@x.io", now);
        assert!(at("2001:db8::1").is_ok());
        assert!(wait(at("2001:db8::2")).is_some());
        assert!(at("2001:db8:0:1::1").is_ok());
    }

    #[test]
    fn memory_stays_bounded_and_keeps_exhausted_keys() {
        let limiter = LoginLimiter::new(2, WINDOW);
        let now = Instant::now();
        let target = ip("10.0.0.1");
        for _ in 0..2 {
            assert!(limiter.attempt_at(target, "a@x.io", now).is_ok());
        }
        for number in 0..MAX_KEYS as u32 {
            let other = IpAddr::from(number.to_be_bytes());
            assert!(limiter.attempt_at(other, "b@x.io", now).is_ok());
        }
        assert_eq!(limiter.lock().len(), MAX_KEYS);
        assert!(wait(limiter.attempt_at(target, "a@x.io", now)).is_some());
    }
}
