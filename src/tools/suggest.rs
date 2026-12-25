use schemars::JsonSchema;
use serde::Deserialize;

use super::Context;
use crate::{
    error::Result,
    suggestions::{self, Idea, Target},
    text::Edit,
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Suggest {
    /// What to change: `rules`, a `skill` or a `plan`.
    target: Target,
    /// The short name of the project. Leave it out for rules and skills that are for all projects.
    #[serde(default)]
    project: Option<String>,
    /// Which skill (its name) or plan (its number) to change. Leave it out for a new one, and for rules.
    #[serde(default)]
    which: Option<String>,
    /// The title of a new plan.
    #[serde(default)]
    title: Option<String>,
    /// The whole new text: the rules in Markdown, a `SKILL.md` with its head, or a plan whose steps are
    /// lines like `- [ ] Do this`.
    #[serde(default)]
    body: Option<String>,
    /// Parts to replace in the present text, instead of `body`. Better for small changes.
    #[serde(default)]
    edits: Vec<Edit>,
    /// Why, in one or two sentences. The person reads this first.
    reason: String,
}

pub async fn suggest(context: &Context<'_>, input: Suggest) -> Result<String> {
    let idea = Idea {
        project: input.project.as_deref(),
        which: input.which.as_deref(),
        title: input.title.as_deref(),
        body: input.body.as_deref(),
        edits: &input.edits,
        reason: &input.reason,
    };
    let replaced = suggestions::suggest(context.app, context.caller, input.target, &idea).await?;
    let first = if replaced { "This takes the place of your earlier suggestion." } else { "Suggested." };
    Ok(format!(
        "{first} Nothing has changed yet: a person decides at {}/suggestions. Tell them about it, and go on \
         with the present text until then.",
        context.address
    ))
}
