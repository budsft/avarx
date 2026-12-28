//! Tells open browsers what changed, so they refetch only that.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use tokio::sync::broadcast;

use crate::{auth::Caller, clock::now_ms, words::words};

words! {
    /// What a browser may have on screen that can become old.
    Topic {
        Projects = "projects",
        Map = "map",
        Varchive = "varchive",
        Rules = "rules",
        Skills = "skills",
        Suggestions = "suggestions",
        Vardrobe = "vardrobe",
        Varkeep = "varkeep",
        Routines = "routines",
        Advice = "advice",
        Tokens = "tokens",
        /// Who is in the workspace, and as what.
        People = "people",
        /// Events were missed; refetch everything on screen.
        Resync = "resync",
        /// The first message of a connection. Its number is that of the last
        /// event before it, which tells the browser whether it missed any.
        Connected = "connected",
    }
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts", rename = "ServerEvent"))]
pub struct Event {
    /// Only its members are told.
    #[serde(skip)]
    #[cfg_attr(test, ts(skip))]
    pub workspace_id: i64,
    pub topic: Topic,
    /// The slug of the project it is about, if it is about one.
    pub project: Option<String>,
}

/// Numbers every event. They start at the current time, so that a number
/// from before a restart never fits.
#[derive(Clone)]
pub struct Events {
    sender: broadcast::Sender<(i64, Event)>,
    last: Arc<Mutex<i64>>,
}

impl Default for Events {
    fn default() -> Self {
        Self { sender: broadcast::channel(256).0, last: Arc::new(Mutex::new(now_ms())) }
    }
}

impl Events {
    fn lock(&self) -> MutexGuard<'_, i64> {
        self.last.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Tells everyone in the caller's workspace. Nobody listening is normal, so
    /// this never fails.
    pub fn send(&self, caller: &Caller, topic: Topic, project: Option<&str>) {
        let event =
            Event { workspace_id: caller.workspace_id, topic, project: project.map(ToOwned::to_owned) };
        let mut last = self.lock();
        *last += 1;
        // Still locked, so that events arrive in the order of their numbers.
        let _ = self.sender.send((*last, event));
    }

    /// The number of the last event.
    pub fn last(&self) -> i64 {
        *self.lock()
    }

    /// Everything from now on, and the number of the last event before that.
    pub fn subscribe(&self) -> (i64, broadcast::Receiver<(i64, Event)>) {
        let last = self.lock();
        (*last, self.sender.subscribe())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_listener_knows_where_it_came_in() {
        let events = Events::default();
        let caller = Caller::for_tests(1);
        let start = events.last();
        events.send(&caller, Topic::Map, Some("one"));
        let (last, mut receiver) = events.subscribe();
        assert_eq!(last, start + 1);
        events.send(&caller, Topic::Varchive, None);
        let (number, event) = receiver.recv().await.unwrap();
        assert_eq!((number, event.topic), (last + 1, Topic::Varchive));
        assert_eq!(events.last(), last + 1);
    }
}
