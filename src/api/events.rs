use std::{convert::Infallible, future::ready, time::Duration};

use axum::{
    extract::State,
    response::sse::{self, KeepAlive, Sse},
};
use futures_util::{Stream, StreamExt, stream};
use tokio_stream::wrappers::BroadcastStream;

use crate::{
    auth::Person,
    events::{Event, Topic},
    state::AppState,
};

/// Browsers reconnect by themselves.
const LIFETIME: Duration = Duration::from_secs(15 * 60);

pub async fn follow(
    State(app): State<AppState>,
    person: Person,
) -> Sse<impl Stream<Item = Result<sse::Event, Infallible>>> {
    let workspace_id = person.workspace_id;
    let listener = app.clone();
    let ended = async move {
        tokio::select! {
            () = listener.shutdown.cancelled() => {}
            () = listener.sessions.until_ended(&person) => {}
            () = tokio::time::sleep(LIFETIME) => {}
        }
    };
    let plain = move |topic| Event { workspace_id, topic, project: None };
    let (last, receiver) = app.events.subscribe();
    let numbers = app.events.clone();
    // The receiver only fails when it was too slow and events were dropped.
    let news = BroadcastStream::new(receiver)
        .map(move |event| event.unwrap_or_else(|_| (numbers.last(), plain(Topic::Resync))));
    let events = stream::iter([(last, plain(Topic::Connected))])
        .chain(news)
        .filter_map(move |(number, event)| {
            let ours = event.workspace_id == workspace_id;
            let message = sse::Event::default().id(number.to_string()).json_data(event);
            ready(message.ok().filter(|_| ours).map(Ok))
        })
        .take_until(Box::pin(ended));
    Sse::new(events).keep_alive(KeepAlive::new().interval(Duration::from_secs(20)))
}
