use std::fmt::Write;

use schemars::JsonSchema;
use serde::Deserialize;

use super::Context;
use crate::{
    advice::{self, Weight},
    clock::written,
    error::Result,
    map,
    projects::{self, Project, Whereabouts},
    routines, rules, skills, varchive,
    varkeep::{self, TaskState},
};

/// A Varchive with more pages than this is searched, and not looked through.
const MAX_TITLES: usize = 40;
const MAX_ADVICE: usize = 8;
const MAX_TASKS: usize = 12;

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
    /// You were given the rules of Avarx when your session began, and do not need them again.
    #[serde(default)]
    knows_rules: bool,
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
        }
        None => {
            text.push_str(
                "Avarx does not know this project yet. If you were asked to map it or to put something \
                 about it here, call `start` again with `create: true`. Otherwise go on without it.\n",
            );
        }
    }
    if !input.knows_rules {
        let rules = rules::told(app, caller, project.as_ref()).await?;
        if !rules.is_empty() {
            let _ = writeln!(text, "\n{rules}");
        }
    }
    let skills = skills::written_for(app, caller, project.as_ref()).await?;
    if !skills.is_empty() {
        text.push_str(
            "\n# Skills these people wrote\n\nUse one when it fits. `skill_read` gives it to you.\n\n",
        );
        for (name, description) in skills {
            let _ = writeln!(text, "- {name}: {description}");
        }
    }
    let routines = routines::list(app, caller).await?;
    let due: Vec<_> = routines.iter().filter(|(card, _)| card.is_due).collect();
    if !due.is_empty() {
        text.push_str("\n# Routines that are due\n\nOnly begin with one when you are asked to.\n\n");
        for (card, last) in due {
            let _ = writeln!(text, "{}", super::routine::line(card, *last));
        }
    }
    if let Some(project) = &project {
        text.push_str("\n# What is here\n\n");
        text.push_str(&found_in(context, project).await?);
    }
    Ok(text)
}

/// One paragraph for each part of a project that has something in it.
async fn found_in(context: &Context<'_>, project: &Project) -> Result<String> {
    let Context { app, caller, .. } = *context;
    let mut text = String::new();
    let (files, described, changed) = map::progress(app, project.id).await?;
    let scan =
        project.scanned_at.map_or("never scanned".into(), |at| format!("scanned {}", written(at)));
    text.push_str("Map: ");
    let _ = match (files, files - described, changed) {
        (0, ..) => writeln!(text, "none yet. The skill `vibemap` draws one."),
        (_, 0, 0) => writeln!(text, "{files} files, all described, {scan}. `map_read` shows your way."),
        (_, missing, changed) => writeln!(
            text,
            "{files} files, {missing} without a description and {changed} changed since, {scan}. \
             `map_read` shows your way."
        ),
    };
    let tasks = varkeep::list(app, caller, project).await?;
    let open: Vec<_> = tasks.iter().filter(|task| task.state != TaskState::Done).collect();
    if !open.is_empty() {
        text.push_str(
            "\nTasks in the Varkeep, to begin with when you are asked to. `varkeep_read` gives you one:\n",
        );
        for task in open.iter().take(MAX_TASKS) {
            let _ = writeln!(text, "{}", task.line());
        }
        if open.len() > MAX_TASKS {
            let _ = writeln!(text, "- and {} more", open.len() - MAX_TASKS);
        }
    }
    let advice = advice::list(app, caller, project).await?;
    let open: Vec<_> = advice
        .iter()
        .filter(|advice| !advice.state.is_settled() && advice.weight != Weight::Know)
        .collect();
    if !open.is_empty() {
        text.push_str("\nAdvice, to look into when you are asked to. `advice_read` gives you one:\n");
        for advice in open.iter().take(MAX_ADVICE) {
            let _ = writeln!(text, "{}", advice.line());
        }
        if open.len() > MAX_ADVICE {
            let _ = writeln!(text, "- and {} more", open.len() - MAX_ADVICE);
        }
    }
    let varchive = varchive::list(app, caller, project).await?;
    if !varchive.pages.is_empty() {
        let titles: Vec<_> =
            varchive.pages.iter().take(MAX_TITLES).map(|page| page.title.as_str()).collect();
        let more = varchive.pages.len() - titles.len();
        let _ = write!(text, "\nVarchive: {}", titles.join("; "));
        let _ = match more {
            0 => writeln!(text, ". `varchive_read` gives you a page."),
            more => writeln!(text, "; and {more} more. `varchive_read` gives you a page."),
        };
    }
    Ok(text)
}
