use std::fmt::Write;

use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use schemars::JsonSchema;
use serde::Deserialize;

use super::Context;
use crate::{
    error::{Error, Result},
    vardrobe::{self, Cut, PieceCard, PieceFile, PieceKind, Stage},
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Find {
    /// Words to look for in names, descriptions and tags.
    #[serde(default)]
    find: Option<String>,
    /// Only one section of the Vardrobe.
    #[serde(default)]
    kind: Option<PieceKind>,
    /// Only what was taken out of this project, by its short name.
    #[serde(default)]
    project: Option<String>,
}

/// Longer lists are not read to the end.
const MAX_FOUND: usize = 60;

pub async fn find(context: &Context<'_>, input: Find) -> Result<String> {
    let words: Vec<String> =
        input.find.unwrap_or_default().split_whitespace().map(str::to_lowercase).collect();
    let fits = |card: &PieceCard| {
        let text = format!("{} {} {} {}", card.name, card.summary, card.kind, card.tags.join(" "));
        let text = text.to_lowercase();
        words.iter().all(|word| text.contains(word))
            && input.kind.is_none_or(|kind| card.kind == kind)
            && input.project.as_ref().is_none_or(|slug| card.project.0.as_ref() == Some(slug))
    };
    let all = vardrobe::list(context.app, context.caller).await?;
    if all.is_empty() {
        return Ok("The Vardrobe is empty. The skill `vibesect` puts something in.".into());
    }
    let found: Vec<_> = all.iter().filter(|card| fits(card)).collect();
    if found.is_empty() {
        return Ok(format!("Nothing fits. There are {} pieces; look for fewer words.", all.len()));
    }
    let mut text = String::new();
    for card in found.iter().take(MAX_FOUND) {
        let _ = write!(text, "- No. {}, {}: {} ({})", card.number, card.kind, card.name, card.project.1);
        if !card.tags.is_empty() {
            let _ = write!(text, " [{}]", card.tags.join(", "));
        }
        let _ = writeln!(text, ". {}", card.summary);
    }
    if found.len() > MAX_FOUND {
        let _ = writeln!(text, "And {} more. Look for something closer.", found.len() - MAX_FOUND);
    }
    text.push_str("\n`vardrobe_get` gives you the code of one.\n");
    Ok(text)
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Get {
    /// The number of the piece.
    number: i64,
    /// The short name of the project you want to use it in. The person then sees where it went.
    #[serde(default)]
    into: Option<String>,
}

pub async fn get(context: &Context<'_>, input: Get) -> Result<String> {
    let piece = vardrobe::read(context.app, context.caller, input.number).await?;
    if let Some(slug) = &input.into {
        let into = context.project(slug).await?;
        vardrobe::take(context.app, context.caller, input.number, &into).await?;
    }
    let card = &piece.card;
    let mut text = format!(
        "# No. {}: {}\n{} from {}{}. {}/vardrobe/{}\n",
        card.number,
        card.name,
        card.kind,
        card.project.1,
        if card.source_path.is_empty() { String::new() } else { format!(", {}", card.source_path) },
        context.address,
        card.number,
    );
    for (title, part) in [("", &card.summary), ("## How to use it\n\n", &piece.how_to)] {
        if !part.is_empty() {
            let _ = write!(text, "\n{title}{part}\n");
        }
    }
    for (title, language, part) in
        [("HTML", "html", &piece.html), ("CSS", "css", &piece.css), ("JavaScript", "js", &piece.js)]
    {
        if !part.is_empty() {
            let _ = write!(text, "\n## {title}, runs on its own\n\n````{language}\n{part}\n````\n");
        }
    }
    for file in &piece.files {
        let _ =
            write!(text, "\n## Original: {}\n\n````\n{}\n````\n", file.path, file.content.trim_end());
    }
    text.push_str(
        "\nMake it fit the project it goes into: its framework, its colours and its rules. What makes the \
         piece special has to stay.\n",
    );
    Ok(text)
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Save {
    /// The short name of the project it is from.
    project: String,
    /// The number of a piece to correct. What you leave out stays as it is. Leave this out for a new one.
    #[serde(default)]
    number: Option<i64>,
    /// What people would call it, in one to four words: "Ghost button", "Search palette".
    #[serde(default)]
    name: Option<String>,
    /// Its section.
    #[serde(default)]
    kind: Option<PieceKind>,
    /// Three to eight words to find it by: how it looks, how it behaves, what it is for.
    #[serde(default)]
    tags: Option<Vec<String>>,
    /// One or two sentences: what it is, and what is special about it.
    #[serde(default)]
    summary: Option<String>,
    /// What to know before using it elsewhere: its states, what it needs, what to watch out for. Markdown.
    #[serde(default)]
    how_to: Option<String>,
    /// The piece as plain HTML, with every state that can be shown next to each other.
    #[serde(default)]
    html: Option<String>,
    /// All CSS it needs, with real values and no variables of the project left open.
    #[serde(default)]
    css: Option<String>,
    /// Plain JavaScript, if it does something.
    #[serde(default)]
    js: Option<String>,
    /// What it looks right on: a `light` or a `dark` ground.
    #[serde(default)]
    stage: Option<Stage>,
    /// An AVIF or JPEG XL under 100 KB, as Base64. Only for parts that a browser cannot show, such as QML.
    #[serde(default)]
    picture: Option<String>,
    /// The file it is mainly from, as a path in the project.
    #[serde(default)]
    source_path: Option<String>,
    /// The original code, cut down to what belongs to the piece.
    #[serde(default)]
    files: Option<Vec<Original>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Original {
    /// Its path in the project.
    path: String,
    /// The code.
    content: String,
}

pub async fn save(context: &Context<'_>, input: Save) -> Result<String> {
    let project = context.project(&input.project).await?;
    let picture = match input.picture {
        Some(text) => {
            // Some programs send the address of a picture, with the type before it.
            let data = text.rsplit_once("base64,").map_or(text.as_str(), |(_, data)| data);
            let data: String = data.split_whitespace().collect();
            Some(BASE64.decode(data).map_err(|_| {
                Error::bad_request("invalid_picture", "the `picture` is not valid Base64")
            })?)
        }
        None => None,
    };
    let is_new = input.number.is_none();
    let files = input.files.map(|files| {
        files.into_iter().map(|Original { path, content }| PieceFile { path, content }).collect()
    });
    let cut = Cut {
        name: input.name,
        kind: input.kind,
        tags: input.tags,
        summary: input.summary,
        how_to: input.how_to,
        html: input.html,
        css: input.css,
        js: input.js,
        stage: input.stage,
        picture,
        source_path: input.source_path,
        files,
    };
    let number = vardrobe::save(context.app, context.caller, &project, input.number, &cut).await?;
    let piece = vardrobe::read(context.app, context.caller, number).await?;
    let mut text = format!(
        "{} No. {number}, {}. {}/vardrobe/{number}\n",
        if is_new { "It hangs in the Vardrobe as" } else { "Changed" },
        piece.card.name,
        context.address,
    );
    for doubt in vardrobe::doubts(&piece) {
        let _ = writeln!(text, "\n{doubt}");
    }
    Ok(text)
}
