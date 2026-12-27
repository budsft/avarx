use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use crate::auth::{Caller, digest, random_secret};

const LIFETIME: Duration = Duration::from_secs(30 * 60);

/// Addresses to which one scan may be sent. They spare the scanner a token of
/// its own. A restart forgets them, and an AI then asks for another one.
#[derive(Default)]
pub struct Tickets {
    waiting: Mutex<HashMap<[u8; 32], Ticket>>,
}

pub struct Ticket {
    pub caller: Caller,
    pub project: String,
    until: Instant,
}

impl Tickets {
    /// The secret part of a new address.
    pub fn issue(&self, caller: &Caller, project: &str) -> String {
        let secret = random_secret();
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.retain(|_, ticket| ticket.until > Instant::now());
        let until = Instant::now() + LIFETIME;
        let ticket = Ticket { caller: caller.clone(), project: project.to_owned(), until };
        waiting.insert(digest(&secret), ticket);
        secret
    }

    /// Ends those of somebody whose rights are not what they were.
    pub fn forget(&self, workspace_id: i64, user_id: i64) {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.retain(|_, Ticket { caller, .. }| {
            (caller.workspace_id, caller.user_id) != (workspace_id, user_id)
        });
    }

    /// Works once.
    pub fn redeem(&self, secret: &str) -> Option<Ticket> {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.remove(&digest(secret)).filter(|ticket| ticket.until > Instant::now())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_works_once() {
        let tickets = Tickets::default();
        let secret = tickets.issue(&Caller::for_tests(1), "boat");
        assert!(tickets.redeem("another").is_none());
        assert_eq!(tickets.redeem(&secret).unwrap().project, "boat");
        assert!(tickets.redeem(&secret).is_none());
    }

    #[test]
    fn an_address_ends_with_the_rights_of_its_person() {
        let tickets = Tickets::default();
        let vera = Caller::for_tests(1);
        let mona = Caller { user_id: 2, ..Caller::for_tests(1) };
        let (hers, other) = (tickets.issue(&mona, "boat"), tickets.issue(&vera, "boat"));
        tickets.forget(1, 2);
        assert!(tickets.redeem(&hers).is_none());
        assert!(tickets.redeem(&other).is_some());
    }
}
