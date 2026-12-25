use std::fmt::Write;

use schemars::JsonSchema;
use serde::Deserialize;

use super::Context;
use crate::{
    clock::written,
    error::{Error, Result},
    routines::{self, Every, Finding, ReportLink, ResultState, RoutineCard},
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Start {
    /// The name of a routine. Without it you get the list, with those that are due.
    #[serde(default)]
    routine: Option<String>,
}

pub async fn start(context: &Context<'_>, input: Start) -> Result<String> {
    let Context { app, caller, .. } = *context;
    if let Some(name) = &input.routine {
        return routines::start(app, caller, name).await;
    }
    let all = routines::list(app, caller).await?;
    if all.is_empty() {
        return Ok(
            "There are no routines. A person writes them in the browser, or you propose one with \
                   `suggest`."
                .into(),
        );
    }
    let mut text = "Begin one with its name as `routine`.\n\n".to_owned();
    for (card, last) in &all {
        let _ = writeln!(text, "{}", line(card, *last));
    }
    Ok(text)
}

/// `- security-alerts: Security alerts, every day, last 2026-12-24 09:10. DUE`.
pub fn line(card: &RoutineCard, last: Option<i64>) -> String {
    let every = match card.every {
        Every::Asked => "only when asked".to_owned(),
        every => format!("every {every}"),
    };
    let last = last.map_or("never run".into(), |at| format!("last {}", written(at)));
    let state = match (card.enabled, card.is_due) {
        (false, _) => " Switched off.",
        (true, true) => " DUE",
        (true, false) => "",
    };
    format!("- `{}`: {}, {every}, {last}.{state}", card.slug, card.name)
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Report {
    /// The number of the run, which `routine_start` gives you.
    run: i64,
    /// One for each project that you are done with.
    results: Vec<Reported>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Reported {
    /// The short name of the project.
    project: String,
    /// `fine` if there was nothing to do, `fixed` if you did something, `attention` if a person has to,
    /// `skipped` if you could not look.
    state: ResultState,
    /// One or two sentences. For `attention`, begin with what the person should do or decide.
    summary: String,
    /// Where to see more, such as a pull request.
    #[serde(default)]
    links: Vec<Link>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Link {
    /// What it leads to, in a few words.
    title: String,
    /// The address, with https://.
    url: String,
}

pub async fn report(context: &Context<'_>, input: Report) -> Result<String> {
    if input.results.is_empty() {
        return Err(Error::bad_request("no_results", "give at least one of the `results`"));
    }
    if input.results.iter().any(|result| result.state == ResultState::Waiting) {
        return Err(Error::bad_request(
            "invalid_state",
            "`waiting` is what a project without a report is; say `skipped` if you could not look",
        ));
    }
    let findings: Vec<Finding> = input
        .results
        .into_iter()
        .map(|Reported { project, state, summary, links }| Finding {
            project,
            state,
            summary,
            links: links.into_iter().map(|Link { title, url }| ReportLink { title, url }).collect(),
        })
        .collect();
    match routines::report(context.app, context.caller, input.run, &findings).await? {
        Some(left) => Ok(format!("Saved. Still without a report:\n\n{left}")),
        None => Ok(format!(
            "Saved. All projects have a report. The person reads them at {}/reports",
            context.address
        )),
    }
}
