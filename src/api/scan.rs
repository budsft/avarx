//! Takes a scan at an address that an AI was given for it.

use axum::extract::{Path, State};

use super::extract::{Address, Body};
use crate::{
    error::{Error, Result},
    map, projects,
    scan::Outline,
    state::AppState,
};

/// Room for the names and links of about ten thousand files.
pub const MAX_BODY: usize = 64 * 1024 * 1024;

/// The answer is printed by the scanner, where the AI reads it.
pub async fn take(
    State(app): State<AppState>,
    Address(address): Address,
    Path(secret): Path<String>,
    Body(outline): Body<Outline>,
) -> Result<String> {
    let ticket = app.scans.redeem(&secret).ok_or_else(|| {
        Error::not_found(
            "used_address",
            "this address was used already or is too old; call `map_scan` again",
        )
    })?;
    let project = projects::find(&app, &ticket.caller, &ticket.project).await?;
    let taken = map::take(&app, &ticket.caller, &project, outline).await?;
    let (_, described, changed) = map::progress(&app, project.id).await?;
    let left = i64::try_from(taken.files).unwrap_or(i64::MAX) - described + changed;
    let mut text = format!(
        "{} files, {} names and {} links are on the map of {}: {address}/{}\n",
        taken.files, taken.names, taken.links, project.name, project.slug
    );
    let changes = [
        (taken.new, "new"),
        (taken.changed, "changed"),
        (taken.renamed, "renamed"),
        (taken.gone, "gone"),
    ];
    let changes: Vec<_> = changes
        .iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, word)| format!("{count} {word}"))
        .collect();
    if !changes.is_empty() {
        text.push_str(&format!("Since the last scan: {}.\n", changes.join(", ")));
    }
    if left > 0 {
        text.push_str(&format!("{left} files are waiting for a description. Go on with `map_work`.\n"));
    } else {
        text.push_str("Every file has a description that still fits.\n");
    }
    Ok(text)
}
