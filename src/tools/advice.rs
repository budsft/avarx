use std::fmt::Write;

use schemars::JsonSchema;
use serde::Deserialize;

use super::Context;
use crate::{
    advice::{self, AdviceState, Piece, Weight},
    error::{Error, Result},
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Read {
    /// The short name of the project.
    project: String,
    /// The number of one piece. Without it you get the list of all.
    #[serde(default)]
    number: Option<i64>,
}

pub async fn read(context: &Context<'_>, input: Read) -> Result<String> {
    let Context { app, caller, address } = *context;
    let project = context.project(&input.project).await?;
    if let Some(number) = input.number {
        let advice = advice::read(app, caller, &project, number).await?;
        let mut text = advice.told(&format!("{address}/{}/advice#advice-{number}", project.slug));
        text.push_str(
            "\nIt was true when it was given. See for yourself whether it still is, and whether it is worth \
             it, before you change anything. If so, call `advice_update` with `doing` before the first \
             change, because the person watches it. At the end, call it with `done` or `dropped`, and a \
             note on what came out. The skill `vibecheck` says more.\n",
        );
        return Ok(text);
    }
    let all = advice::list(app, caller, &project).await?;
    if all.is_empty() {
        return Ok(
            "There is no advice on this project yet. The skill `vibecheck` says how to give some."
                .into(),
        );
    }
    let (settled, open): (Vec<_>, Vec<_>) = all.iter().partition(|advice| advice.state.is_settled());
    let mut text = String::new();
    for (title, list) in
        [("Open", open), ("Settled, so do not bring it up again without something new", settled)]
    {
        if !list.is_empty() {
            let _ = writeln!(text, "{title}:");
            for advice in list {
                let _ = writeln!(text, "{}", advice.line());
            }
            text.push('\n');
        }
    }
    text.push_str("`advice_read` with a `number` gives you all of one.\n");
    Ok(text)
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Give {
    /// The short name of the project.
    project: String,
    /// All you have to say, in one go.
    advice: Vec<Given>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Given {
    /// `fix`: something is wrong, or will hurt. `improve`: it works, but costs something every time.
    /// `know`: there is nothing to do, but whoever changes things here should know it.
    weight: Weight,
    /// What to do or to know, clear on its own and in up to ten words: "Keep the data folder out of git".
    title: String,
    /// What is the case, why it matters, and what you would do, in two to five sentences. Markdown, with
    /// paths in backticks.
    text: String,
    /// What it is about: paths, `path#Name` or regions, as they are on the map. It is marked there.
    #[serde(default)]
    places: Vec<String>,
    /// Only to change a piece that is there, or to bring one up again.
    #[serde(default)]
    number: Option<i64>,
}

pub async fn give(context: &Context<'_>, input: Give) -> Result<String> {
    let project = context.project(&input.project).await?;
    if input.advice.is_empty() {
        return Err(Error::bad_request("no_advice", "give at least one piece of `advice`"));
    }
    let pieces: Vec<Piece> = input
        .advice
        .into_iter()
        .map(|Given { weight, title, text, places, number }| Piece {
            number,
            weight,
            title,
            body: text,
            places,
        })
        .collect();
    let (numbers, strangers) = advice::give(context.app, context.caller, &project, &pieces).await?;
    let mut text = "Saved:\n".to_owned();
    for (number, piece) in numbers.iter().zip(&pieces) {
        let _ = writeln!(text, "- advice {number}: {}", piece.title.trim());
    }
    if !strangers.is_empty() {
        let _ = writeln!(text, "\nNot on the map, so not marked there: {}", strangers.join(", "));
    }
    let _ = writeln!(
        text,
        "\nThe person reads it at {}/{}/advice. Tell them the numbers and titles, and that they can say \
         \"look into advice {}\". Do not begin with any of it by yourself.",
        context.address, project.slug, numbers[0],
    );
    Ok(text)
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Update {
    /// The short name of the project.
    project: String,
    /// The pieces you have news about.
    advice: Vec<News>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct News {
    /// The number of the piece.
    number: i64,
    /// `doing` when you begin, `done` when it is carried out or has settled itself, `dropped` if it is not
    /// true or not worth it, `open` to put it back.
    state: AdviceState,
    /// What you did and where, or why nothing is to be done. Needed for `done` and `dropped`.
    #[serde(default)]
    note: Option<String>,
}

pub async fn update(context: &Context<'_>, input: Update) -> Result<String> {
    let project = context.project(&input.project).await?;
    if input.advice.is_empty() {
        return Err(Error::bad_request("no_advice", "say which piece of `advice` you have news about"));
    }
    for News { number, state, note } in &input.advice {
        advice::change(context.app, context.caller, &project, *number, *state, note.as_deref()).await?;
    }
    let all = advice::list(context.app, context.caller, &project).await?;
    let open = all.iter().filter(|advice| !advice.state.is_settled()).count();
    Ok(match open {
        0 => "Saved. No advice is open any more.".into(),
        open => format!("Saved. {open} still open; begin with another one only when you are asked to."),
    })
}
