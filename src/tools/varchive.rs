use std::fmt::Write;

use schemars::JsonSchema;
use serde::Deserialize;

use super::Context;
use crate::{
    clock::written,
    error::{Error, Result},
    text::{Edit, edited},
    varchive::{self, PageText},
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Read {
    /// The short name of the project.
    project: String,
    /// The title or address of a page. Without it you get the list of pages.
    #[serde(default)]
    page: Option<String>,
    /// A text to look for on all pages.
    #[serde(default)]
    find: Option<String>,
}

pub async fn read(context: &Context<'_>, input: Read) -> Result<String> {
    let Context { app, caller, address } = *context;
    let project = context.project(&input.project).await?;
    let mut text = String::new();
    if let Some(name) = &input.page {
        let page = varchive::read(app, caller, &project, name).await?;
        let card = &page.card;
        let by = if card.via.is_empty() { card.who.as_deref().unwrap_or("somebody") } else { &card.via };
        let _ = writeln!(
            text,
            "# {}\n{address}/{}/varchive/{}, changed {} by {by}{}\n\n{}",
            card.title,
            project.slug,
            card.slug,
            written(card.updated_at),
            if card.sensitive {
                ", sensitive: do not repeat it outside of this conversation"
            } else {
                ""
            },
            page.body,
        );
        return Ok(text);
    }
    if let Some(find) = input.find.as_deref().filter(|find| !find.trim().is_empty()) {
        let found = varchive::search(app, caller, &project, find).await?;
        if found.is_empty() {
            return Ok(format!(
                "No page says {find:?}. `varchive_read` without `find` lists all of them."
            ));
        }
        for (_, title, line) in found {
            let _ = writeln!(text, "- {title}: {line}");
        }
        return Ok(text);
    }
    let list = varchive::list(app, caller, &project).await?;
    if list.pages.is_empty() {
        text.push_str("There are no pages yet. The skill `vibescribe` says what belongs on one.\n");
    }
    for page in &list.pages {
        let sensitive = if page.sensitive { ", sensitive" } else { "" };
        let _ = writeln!(text, "- {} (changed {}{sensitive})", page.title, written(page.updated_at));
    }
    if list.hidden > 0 {
        let _ = writeln!(
            text,
            "And {} that you are not allowed to read, because they are sensitive.",
            list.hidden
        );
    }
    Ok(text)
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WritePage {
    /// The short name of the project.
    project: String,
    /// The title or address of the page to change. Leave it out for a new page.
    #[serde(default)]
    page: Option<String>,
    /// The title of a new page, or another title for an old one.
    #[serde(default)]
    title: Option<String>,
    /// The whole text in Markdown, without the title.
    #[serde(default)]
    body: Option<String>,
    /// Parts to replace, instead of `body`. Better for small changes, and it keeps the rest as it is.
    #[serde(default)]
    edits: Vec<Edit>,
    /// Only shown to people, and to AIs that are allowed to see it.
    #[serde(default)]
    sensitive: Option<bool>,
}

pub async fn write(context: &Context<'_>, input: WritePage) -> Result<String> {
    let Context { app, caller, address } = *context;
    let project = context.project(&input.project).await?;
    let at = |slug: &str| format!("{address}/{}/varchive/{slug}", project.slug);
    let Some(name) = &input.page else {
        let title =
            input.title.ok_or_else(|| Error::bad_request("no_title", "a new page needs a `title`"))?;
        let body = match input.body {
            Some(body) => body,
            None => edited("", &input.edits)?,
        };
        let sensitive = input.sensitive.unwrap_or(false);
        let text = PageText { title, body, sensitive, updated_at: None };
        let slug = varchive::add(app, caller, &project, &text).await.map_err(|error| match error {
            Error::Conflict { code: "page_exists", message } => Error::Conflict {
                code: "page_exists",
                message: format!("{message}; read it, and change it with `page` and `edits`"),
            },
            other => other,
        })?;
        return Ok(format!("Added {}", at(&slug)));
    };
    let page = varchive::read(app, caller, &project, name).await?;
    let body = match input.body {
        Some(body) => body,
        None => edited(&page.body, &input.edits)?,
    };
    let text = PageText {
        title: input.title.unwrap_or(page.card.title),
        body,
        sensitive: input.sensitive.unwrap_or(page.card.sensitive),
        updated_at: Some(page.card.updated_at),
    };
    varchive::change(app, caller, &project, &page.card.slug, &text).await?;
    Ok(format!("Changed {}. What it said before is kept.", at(&page.card.slug)))
}
