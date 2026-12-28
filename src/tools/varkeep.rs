use std::fmt::Write;

use schemars::JsonSchema;
use serde::Deserialize;

use super::Context;
use crate::{
    error::{Error, Result},
    varkeep::{self, Entry, TaskState},
};

/// What was done before that is rarely asked for.
const MAX_DONE: usize = 10;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Read {
    /// The short name of the project.
    project: String,
    /// The number of one task. Without it you get the list.
    #[serde(default)]
    number: Option<i64>,
}

pub async fn read(context: &Context<'_>, input: Read) -> Result<String> {
    let Context { app, caller, address } = *context;
    let project = context.project(&input.project).await?;
    if let Some(number) = input.number {
        let task = varkeep::read(app, caller, &project, number).await?;
        return Ok(task.told(&format!("{address}/{}/varkeep#task-{number}", project.slug)));
    }
    let all = varkeep::list(app, caller, &project).await?;
    if all.is_empty() {
        return Ok(
            "The Varkeep of this project is empty. When the person says \"taskeep that\", the skill \
                   `taskeep` says how to put something there."
                .into(),
        );
    }
    let (done, open): (Vec<_>, Vec<_>) = all.iter().partition(|task| task.state == TaskState::Done);
    let mut text = String::new();
    if open.is_empty() {
        text.push_str("Everything is done.\n");
    }
    for task in open {
        let _ = writeln!(text, "{}", task.line());
    }
    if !done.is_empty() {
        text.push_str("\nDone last:\n");
    }
    for task in done.iter().take(MAX_DONE) {
        let _ = writeln!(text, "{}", task.line());
    }
    text.push_str(
        "\n`varkeep_read` with a `number` gives you all of one. Begin with one only when you are asked to.\n",
    );
    Ok(text)
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Keep {
    /// The short name of the project.
    project: String,
    /// All that you were asked to put down, in one go: a task for each thing that can be done on its own.
    tasks: Vec<Kept>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Kept {
    /// What to do, clear on its own and in up to ten words: "Remember the last stop of a rider".
    title: String,
    /// One to three sentences for somebody who has not seen this conversation: what is wanted and why, and
    /// what the person has decided already. Only what was said: no guesses, no steps, and not how to do it.
    /// Leave it out if the title says everything.
    #[serde(default)]
    text: String,
    /// Only to write a task anew that an AI has put down.
    #[serde(default)]
    number: Option<i64>,
}

pub async fn keep(context: &Context<'_>, input: Keep) -> Result<String> {
    let project = context.project(&input.project).await?;
    if input.tasks.is_empty() {
        return Err(Error::bad_request("no_tasks", "give at least one task in `tasks`"));
    }
    let entries: Vec<Entry> = input
        .tasks
        .into_iter()
        .map(|Kept { title, text, number }| Entry { number, title, body: text })
        .collect();
    let numbers = varkeep::keep(context.app, context.caller, &project, &entries).await?;
    let mut text = "In the Varkeep:\n".to_owned();
    for (number, entry) in numbers.iter().zip(&entries) {
        let _ = writeln!(text, "- task {number}: {}", entry.title.trim());
    }
    let _ = writeln!(
        text,
        "\nThe person sees it at {}/{}/varkeep. Tell them the numbers and titles in a line or two, and that \
         they can say \"do task {}\" at any time. Do not begin with it, and go on with what you were doing.",
        context.address, project.slug, numbers[0],
    );
    Ok(text)
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Update {
    /// The short name of the project.
    project: String,
    /// The number of the task.
    number: i64,
    /// `doing` when you begin, `done` when it works, `open` to put it back or to add a note to it.
    state: TaskState,
    /// What you did and where, or what is in the way. It takes the place of an earlier note. Needed for
    /// `done` and `open`.
    #[serde(default)]
    note: Option<String>,
}

pub async fn update(context: &Context<'_>, input: Update) -> Result<String> {
    let Context { app, caller, .. } = *context;
    let project = context.project(&input.project).await?;
    varkeep::progress(app, caller, &project, input.number, input.state, input.note.as_deref()).await?;
    let open = varkeep::list(app, caller, &project).await?;
    let open = open.iter().filter(|task| task.state != TaskState::Done).count();
    Ok(match (input.state, open) {
        (TaskState::Doing, _) => {
            format!("Saved. Call this again with `done` and a note when task {} works.", input.number)
        }
        (_, 0) => "Saved. The Varkeep has nothing open any more.".into(),
        (_, open) => {
            format!(
                "Saved. {open} in the Varkeep are not done; begin with one only when you are asked to."
            )
        }
    })
}
