use std::{
    collections::HashMap,
    convert::Infallible,
    net::{IpAddr, Ipv6Addr, SocketAddr},
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::{
    extract::{ConnectInfo, FromRequestParts},
    http::request::Parts,
};

use crate::error::{Error, Result};

const FREE_ATTEMPTS: u32 = 5;
const MAX_DELAY: Duration = Duration::from_secs(5 * 60);
/// What one network address may miss in total, whomever it claims to speak
/// for. Where no proxy stands in front, that claim is free to invent.
const FREE_FOR_ADDRESS: u32 = 30;
/// A proxy speaks for everybody, so this wait must not lock everyone out.
const MAX_DELAY_FOR_ADDRESS: Duration = Duration::from_secs(10);
const FORGET_AFTER: Duration = Duration::from_secs(30 * 60);

/// Who is trying to sign in: the peer address plus what the nearest proxy
/// reported, so one visitor behind a proxy cannot lock out the others.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ClientKey {
    peer: Option<IpAddr>,
    forwarded: Option<String>,
}

impl<S: Send + Sync> FromRequestParts<S> for ClientKey {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Infallible> {
        let peer = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ConnectInfo(address)| network_of(address.ip()));
        let forwarded = parts
            .headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.rsplit(',').next())
            .map(|value| value.trim().chars().take(64).collect());
        Ok(Self { peer, forwarded })
    }
}

/// One IPv6 customer has 2^64 addresses, which count as one.
fn network_of(address: IpAddr) -> IpAddr {
    match address.to_canonical() {
        IpAddr::V6(address) => Ipv6Addr::from_bits(address.to_bits() & (u128::MAX << 64)).into(),
        address => address,
    }
}

struct Attempts {
    failures: u32,
    last: Instant,
}

/// Slows down guessing: after a few misses the wait doubles each time.
#[derive(Default)]
pub struct Throttle {
    clients: Mutex<HashMap<ClientKey, Attempts>>,
}

fn delay(failures: u32, free: u32, longest: Duration) -> Duration {
    match failures.checked_sub(free) {
        None => Duration::ZERO,
        Some(extra) => Duration::from_secs(1 << extra.min(9)).min(longest),
    }
}

impl ClientKey {
    /// The same address, without what it claims.
    fn address(&self) -> Self {
        Self { peer: self.peer, forwarded: None }
    }
}

impl Throttle {
    pub fn check(&self, client: &ClientKey) -> Result<()> {
        let clients = self.clients.lock().map_err(|_| Error::Internal)?;
        let wait = |key: &ClientKey, free: u32, longest: Duration| {
            clients.get(key).map_or(Duration::ZERO, |attempts| {
                delay(attempts.failures, free, longest).saturating_sub(attempts.last.elapsed())
            })
        };
        let claimed = wait(client, FREE_ATTEMPTS, MAX_DELAY);
        let wait = if client.forwarded.is_some() {
            claimed.max(wait(&client.address(), FREE_FOR_ADDRESS, MAX_DELAY_FOR_ADDRESS))
        } else {
            claimed
        };
        if wait.is_zero() {
            Ok(())
        } else {
            Err(Error::TooManyRequests { retry_after: wait.as_secs().max(1) })
        }
    }

    pub fn failed(&self, client: ClientKey) {
        let Ok(mut clients) = self.clients.lock() else { return };
        clients.retain(|_, attempts| attempts.last.elapsed() < FORGET_AFTER);
        let mut count = |key: ClientKey| {
            let attempts = clients.entry(key).or_insert(Attempts { failures: 0, last: Instant::now() });
            attempts.failures += 1;
            attempts.last = Instant::now();
        };
        if client.forwarded.is_some() {
            count(client.address());
        }
        count(client);
    }

    pub fn succeeded(&self, client: &ClientKey) {
        if let Ok(mut clients) = self.clients.lock() {
            clients.remove(client);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_failures_wait_longer_and_success_clears_them() {
        let throttle = Throttle::default();
        let client = ClientKey { peer: None, forwarded: Some("203.0.113.9".into()) };
        let other = ClientKey { peer: None, forwarded: Some("203.0.113.10".into()) };
        for _ in 0..FREE_ATTEMPTS - 1 {
            throttle.failed(client.clone());
            throttle.check(&client).unwrap();
        }
        throttle.failed(client.clone());
        assert!(matches!(throttle.check(&client), Err(Error::TooManyRequests { .. })));
        throttle.check(&other).unwrap();
        throttle.succeeded(&client);
        throttle.check(&client).unwrap();
        assert_eq!(delay(FREE_ATTEMPTS + 2, FREE_ATTEMPTS, MAX_DELAY), Duration::from_secs(4));
        assert_eq!(delay(u32::MAX, FREE_ATTEMPTS, MAX_DELAY), MAX_DELAY);
    }

    #[test]
    fn claiming_to_be_somebody_else_each_time_does_not_help() {
        let throttle = Throttle::default();
        let guess = |number: u32| ClientKey {
            peer: Some("198.51.100.7".parse().unwrap()),
            forwarded: Some(format!("10.0.0.{number}")),
        };
        for number in 0..FREE_FOR_ADDRESS {
            throttle.check(&guess(number)).unwrap();
            throttle.failed(guess(number));
        }
        assert!(matches!(throttle.check(&guess(99)), Err(Error::TooManyRequests { retry_after: 1 })));
        let elsewhere = ClientKey { peer: Some("203.0.113.9".parse().unwrap()), forwarded: None };
        throttle.check(&elsewhere).unwrap();
    }

    #[test]
    fn neighbouring_ipv6_addresses_count_as_one() {
        let network = |text: &str| network_of(text.parse().unwrap()).to_string();
        assert_eq!(network("2001:db8:1:2:3:4:5:6"), "2001:db8:1:2::");
        assert_eq!(network("::ffff:192.0.2.1"), "192.0.2.1");
        assert_eq!(network("192.0.2.1"), "192.0.2.1");
    }
}
