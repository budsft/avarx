use std::fmt::Write;

use schemars::JsonSchema;
use serde::Deserialize;

use super::Context;
use crate::{
    error::{Error, Result},
    map::{self, Description},
};

/// Telling more of them at once would only fill the answer.
const MAX_PROBLEMS: usize = 15;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OfProject {
    /// The short name of the project.
    project: String,
}

/// Gives the command that scans a project.
pub async fn scan(context: &Context<'_>, input: OfProject) -> Result<String> {
    context.caller.must_write()?;
    let project = context.project(&input.project).await?;
    let secret = context.app.scans.issue(context.caller, &project.slug);
    let to = format!("{}/scan/{secret}", context.address);
    let image = context.app.config.image.as_deref().unwrap_or(PUBLISHED_IMAGE);
    let docker = format!("docker run --rm --network host -v .:/src:ro {image} scan /src --to {to}");
    let program = own_program(context);
    let command = program.as_ref().map(|program| format!("{program} scan --to {to}"));

    let mut text = format!(
        "Run this in the project's folder, as it is. It sends paths, names and links, and no code. The \
         address works once, in the next 30 minutes.\n\n  {}\n\n",
        command.as_ref().unwrap_or(&docker),
    );
    if command.is_some() {
        let _ = write!(
            text,
            "If there is no such program, you are on another computer than Avarx. There, Docker does the \
             same:\n\n  {docker}\n\n",
        );
    } else {
        text.push_str(
            "If it may not read the files, add `--user` with your own user and group number.\n",
        );
        if is_on_this_computer(context.address) {
            text.push_str(
                "With Docker on macOS or Windows, write `host.docker.internal` in the address, in place of \
                 this computer.\n",
            );
        }
        let _ = write!(
            text,
            "\nWithout Docker, the program `avarx` can do it, if it is installed: `avarx scan --to {to}`.\n\n",
        );
    }
    text.push_str(
        "If neither is possible, skip the scan. Look at the source files yourself, and `map_write` adds the \
         files, and the names in `names` and `links`, that it does not know.\n",
    );
    Ok(text)
}

/// Scans where neither this program nor the image it runs from is known.
const PUBLISHED_IMAGE: &str = concat!("ghcr.io/budsft/avarx:", env!("CARGO_PKG_VERSION"));

fn is_on_this_computer(address: &str) -> bool {
    ["//localhost", "//127.0.0.1"].iter().any(|here| address.contains(here))
}

/// The server is a scanner as well. An AI on the same computer can run it,
/// unless it is shut into a container.
fn own_program(context: &Context<'_>) -> Option<String> {
    if context.app.config.image.is_some() || !is_on_this_computer(context.address) {
        return None;
    }
    let path = std::env::current_exe().ok()?.into_os_string().into_string().ok()?;
    // Linux adds this when the program was built anew while it ran.
    let path = path.strip_suffix(" (deleted)").unwrap_or(&path);
    let is_plain = !path.contains(char::is_whitespace);
    std::path::Path::new(path)
        .exists()
        .then(|| if is_plain { path.to_owned() } else { format!("\"{path}\"") })
}

pub async fn work(context: &Context<'_>, input: OfProject) -> Result<String> {
    let project = context.project(&input.project).await?;
    let work = map::work(context.app, &project).await?;
    Ok(work.unwrap_or_else(|| "Every file has a description that still fits.".into()))
}

pub async fn write(context: &Context<'_>, input: Description) -> Result<String> {
    let project = context.project(&input.project).await?;
    let done = map::describe(context.app, context.caller, &project, &input).await?;
    let saved = [
        (done.regions, "regions"),
        (done.files, "files"),
        (done.names, "names"),
        (done.outside, "outside things"),
        (done.links, "links"),
        (done.removed, "removals"),
    ];
    let saved: Vec<_> = saved
        .iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, what)| format!("{count} {what}"))
        .collect();
    let mut text = if saved.is_empty() {
        "Nothing was saved.\n".to_owned()
    } else {
        format!("Saved: {}.\n", saved.join(", "))
    };
    if !done.problems.is_empty() {
        let refused: usize = done.problems.iter().map(|problem| problem.lines).sum();
        let _ = writeln!(text, "\nNot saved: {refused} lines. Correct them and send only these again.");
        for problem in done.problems.iter().take(MAX_PROBLEMS) {
            let _ = write!(text, "- {}: `{}`", problem.why, problem.first);
            let _ = match problem.lines {
                1 => writeln!(text),
                lines => writeln!(text, " and {} more", lines - 1),
            };
        }
        if done.problems.len() > MAX_PROBLEMS {
            let _ = writeln!(text, "- and {} other mistakes", done.problems.len() - MAX_PROBLEMS);
        }
    }
    text.push('\n');
    match map::work(context.app, &project).await? {
        Some(work) => text.push_str(&work),
        None => {
            let _ = writeln!(
                text,
                "Every file has a description that still fits. The map is at {}/{}",
                context.address, project.slug
            );
        }
    }
    Ok(text)
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Read {
    /// The short name of the project.
    project: String,
    /// A region, a path, `path#Name` or `outside:key`. Gives what it is for and everything it is
    /// linked to, in both directions.
    #[serde(default)]
    about: Option<String>,
    /// A text to look for in names and descriptions.
    #[serde(default)]
    find: Option<String>,
}

pub async fn read(context: &Context<'_>, input: Read) -> Result<String> {
    let project = context.project(&input.project).await?;
    if let Some(key) = &input.about {
        return match map::about(context.app, &project, key).await? {
            Some(text) => Ok(text),
            None => {
                let near =
                    map::search(context.app, &project, key.rsplit('/').next().unwrap_or(key)).await?;
                Err(Error::not_found(
                    "unknown_place",
                    format!("there is no {key:?} on the map. Close to it:\n{near}"),
                ))
            }
        };
    }
    match &input.find {
        Some(text) => map::search(context.app, &project, text).await,
        None => map::overview(context.app, &project).await,
    }
}
