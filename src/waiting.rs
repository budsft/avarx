//! What waits for a person, for the front page and the marks on the menu.

use serde::Serialize;

use crate::{
    auth::Caller,
    error::Result,
    routines::{self, Attention},
    state::App,
    suggestions,
};

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Waiting {
    /// How many suggestions nobody has decided on.
    pub suggestions: i64,
    /// What came up in a routine.
    pub attention: Vec<Attention>,
}

pub async fn read(app: &App, caller: &Caller) -> Result<Waiting> {
    let suggestions = suggestions::count(app, caller).await?;
    let attention = routines::attention(app, caller).await?;
    Ok(Waiting { suggestions, attention })
}
