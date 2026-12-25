use std::fmt::Write;

use schemars::JsonSchema;
use serde::Deserialize;

use super::Context;
use crate::{
    error::Result,
    map,
    projects::{self, Whereabouts},
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Start {
    /// The folder you are working in, as an absolute path.
    #[serde(default)]
    folder: Option<String>,
    /// What `git remote get-url origin` prints, if there is a repository.
    #[serde(default)]
    repo: Option<String>,
    /// The short name of a project, when you already know it.
    #[serde(default)]
    project: Option<String>,
    /// Add the project if Avarx does not know it yet. Only when you were asked to map it or to put
    /// something about it here.
    #[serde(default)]
    create: bool,
    /// Its name if it is added. Otherwise the name of the folder.
    #[serde(default)]
    name: Option<String>,
    /// One sentence on what the project is, if it is added.
    #[serde(default)]
    summary: Option<String>,
}

pub async fn start(context: &Context<'_>, input: Start) -> Result<String> {
    let Context { app, caller, address } = *context;
    let whereabouts = Whereabouts {
        project: input.project.as_deref(),
        repo: input.repo.as_deref(),
        folder: input.folder.as_deref(),
    };
    let mut project = projects::recognise(app, caller, &whereabouts).await?;
    if project.is_none() && input.create {
        let summary = input.summary.as_deref().unwrap_or_default();
        project = Some(projects::add(app, caller, input.name.as_deref(), summary, &whereabouts).await?);
    }

    let mut text = String::new();
    match &project {
        Some(project) => {
            let _ = writeln!(text, "Project: {} (short name `{}`)", project.name, project.slug);
            let _ = writeln!(text, "In the browser: {address}/{}", project.slug);
            let (files, described, changed) = map::progress(app, project.id).await?;
            text.push_str("\nMap: ");
            let _ = match (files, files - described, changed) {
                (0, ..) => writeln!(text, "none yet. The skill `vibemap` draws one."),
                (_, 0, 0) => writeln!(text, "{files} files, all described. `map_read` shows your way."),
                (_, missing, changed) => writeln!(
                    text,
                    "{files} files, {missing} without a description and {changed} changed since. \
                     `map_read` shows your way."
                ),
            };
        }
        None => {
            text.push_str(
                "Avarx does not know this project yet. If you were asked to map it or to put something \
                 about it here, call `start` again with `create: true`. Otherwise go on without it.\n",
            );
        }
    }
    Ok(text)
}
