//! The Varkeep: tasks that somebody wants to have done one day, in a few
//! sentences. How to do one is planned when the work begins, because the code
//! has changed by then. Every task has a number, so that somebody can say "do
//! task 3". Nothing happens before they do.

use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Sqlite, Transaction};

use crate::{
    activity::{self, Action},
    auth::Caller,
    clock::{now_ms, written},
    error::{Error, Result},
    events::Topic,
    projects::Project,
    state::App,
    text::must_be_seen,
    varchive::{self, Mentions},
    words::words,
};

const MAX_TITLE: usize = 120;
const MAX_LETTERS: usize = 20_000;
/// An AI that needs more than this has written a plan.
const MAX_LETTERS_OF_AN_AI: usize = 1_500;
const MAX_NOTE: usize = 2_000;

words! {
    TaskState { Open = "open", Doing = "doing", Done = "done" }
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub number: i64,
    pub title: String,
    pub body: String,
    /// What the text and the note refer to.
    pub mentions: Mentions,
    pub state: TaskState,
    /// What came out of it, or what is in the way.
    pub note: String,
    /// When its text last changed, and by whom.
    pub written_at: i64,
    pub who: Option<String>,
    pub via: String,
    pub updated_at: i64,
    /// Who changed its state: a person, and the token they used if it was an AI.
    pub updated_by: (Option<String>, String),
}

/// A task on the front page, among those of all projects.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct OpenTask {
    /// Slug and name.
    pub project: (String, String),
    pub number: i64,
    pub title: String,
    pub state: TaskState,
}

/// A task as a person writes it.
#[derive(Debug, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TaskText {
    pub title: String,
    pub body: String,
    /// `writtenAt` of the task that was changed, or nothing for a new one.
    pub written_at: Option<i64>,
}

/// A task to put down.
#[derive(Debug)]
pub struct Entry {
    /// To write one anew that an AI has written.
    pub number: Option<i64>,
    pub title: String,
    pub body: String,
}

#[derive(FromRow)]
struct Row {
    number: i64,
    title: String,
    body: String,
    state: TaskState,
    note: String,
    written_at: i64,
    who: Option<String>,
    written_via: String,
    updated_at: i64,
    updated_who: Option<String>,
    updated_via: String,
}

/// What is being worked on, then what is open with the newest first, and then
/// what was done last.
pub async fn list(app: &App, caller: &Caller, project: &Project) -> Result<Vec<Task>> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT t.number, t.title, t.body, t.state, t.note, t.written_at, w.username AS who, t.written_via,
                t.updated_at, u.username AS updated_who, t.updated_via
           FROM tasks t LEFT JOIN users w ON w.id = t.written_by LEFT JOIN users u ON u.id = t.updated_by
          WHERE t.project_id = ?1
          ORDER BY CASE t.state WHEN 'doing' THEN 0 WHEN 'open' THEN 1 ELSE 2 END,
                   CASE t.state WHEN 'done' THEN t.updated_at END DESC, t.number DESC",
    )
    .bind(project.id)
    .fetch_all(&app.db.read)
    .await?;
    let texts: Vec<String> = rows.iter().map(|row| format!("{}\n{}", row.body, row.note)).collect();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    let mentions = varchive::mentions_in(app, caller, project, &texts).await?;
    Ok(rows
        .into_iter()
        .zip(mentions)
        .map(|(row, mentions)| Task {
            number: row.number,
            title: row.title,
            body: row.body,
            mentions,
            state: row.state,
            note: row.note,
            written_at: row.written_at,
            who: row.who,
            via: row.written_via,
            updated_at: row.updated_at,
            updated_by: (row.updated_who, row.updated_via),
        })
        .collect())
}

/// What is not done yet in any project.
pub async fn open(app: &App, caller: &Caller) -> Result<Vec<OpenTask>> {
    let rows: Vec<(String, String, i64, String, TaskState)> = sqlx::query_as(
        "SELECT p.slug, p.name, t.number, t.title, t.state
           FROM tasks t JOIN projects p ON p.id = t.project_id
          WHERE p.workspace_id = ?1 AND t.state <> 'done'
          ORDER BY t.state = 'open', t.written_at DESC, t.id DESC",
    )
    .bind(caller.workspace_id)
    .fetch_all(&app.db.read)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(slug, name, number, title, state)| OpenTask {
            project: (slug, name),
            number,
            title,
            state,
        })
        .collect())
}

pub async fn read(app: &App, caller: &Caller, project: &Project, number: i64) -> Result<Task> {
    let all = list(app, caller, project).await?;
    all.into_iter().find(|task| task.number == number).ok_or_else(|| unknown(number))
}

fn unknown(number: i64) -> Error {
    Error::not_found("unknown_task", format!("there is no task {number} in this project"))
}

/// The title and text as they are stored.
fn checked(caller: &Caller, title: &str, body: &str) -> Result<(String, String)> {
    let title = title.trim().trim_end_matches('.');
    if title.is_empty() || title.chars().count() > MAX_TITLE || title.chars().any(char::is_control) {
        return Err(Error::bad_request(
            "invalid_title",
            format!("a task needs a title of 1 to {MAX_TITLE} characters"),
        ));
    }
    let body = body.replace("\r\n", "\n");
    let body = body.trim();
    let length = body.chars().count();
    if caller.token.is_some() && length > MAX_LETTERS_OF_AN_AI {
        return Err(Error::bad_request(
            "too_long",
            format!(
                "{title:?} has {length} characters, and a task is not a plan: say in one to three sentences \
                 what is wanted and why, and leave out how to do it. Nothing was saved"
            ),
        ));
    }
    if length > MAX_LETTERS {
        return Err(Error::bad_request(
            "too_long",
            format!("a task has room for {MAX_LETTERS} characters"),
        ));
    }
    Ok((title.to_owned(), body.to_owned()))
}

/// Puts tasks down, all or nothing. Gives their numbers.
pub async fn keep(app: &App, caller: &Caller, project: &Project, entries: &[Entry]) -> Result<Vec<i64>> {
    caller.must_write()?;
    let mut tx = app.db.write().await?;
    let mut numbers = Vec::with_capacity(entries.len());
    let mut new = Vec::new();
    for entry in entries {
        let (title, body) = checked(caller, &entry.title, &entry.body)?;
        let number = match entry.number {
            Some(number) => {
                let via: Option<String> = sqlx::query_scalar(
                    "SELECT written_via FROM tasks WHERE project_id = ?1 AND number = ?2",
                )
                .bind(project.id)
                .bind(number)
                .fetch_optional(&mut *tx)
                .await?;
                // What a person has written says what they want, in their words.
                if via.ok_or_else(|| unknown(number))?.is_empty() {
                    return Err(Error::bad_request(
                        "not_yours",
                        format!(
                            "a person has written task {number}, so its text stays as it is; put what is to \
                             be added into its `note`, with `varkeep_update`. Nothing was saved"
                        ),
                    ));
                }
                write(&mut tx, caller, project, number, &title, &body).await?;
                number
            }
            None => {
                must_be_new(&mut tx, project, &title).await?;
                let number: i64 = sqlx::query_scalar(
                    "UPDATE projects SET tasks = tasks + 1 WHERE id = ?1 RETURNING tasks",
                )
                .bind(project.id)
                .fetch_one(&mut *tx)
                .await?;
                sqlx::query(
                    "INSERT INTO tasks(project_id, number, title, body, written_at, written_by, written_via,
                                       updated_at, updated_by, updated_via)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?5, ?6, ?7)",
                )
                .bind(project.id)
                .bind(number)
                .bind(&title)
                .bind(&body)
                .bind(now_ms())
                .bind(caller.user_id)
                .bind(caller.via())
                .execute(&mut *tx)
                .await?;
                new.push(title);
                number
            }
        };
        numbers.push(number);
    }
    let about = if let [title] = new.as_slice() { title } else { "" };
    if !new.is_empty() {
        let count = i64::try_from(new.len()).unwrap_or(i64::MAX);
        activity::note(&mut tx, caller, Some(project.id), Action::AddedTask, about, count).await?;
    }
    tx.commit().await?;
    app.events.send(caller, Topic::Varkeep, Some(&project.slug));
    Ok(numbers)
}

/// The same thing twice would be done twice.
async fn must_be_new(
    tx: &mut Transaction<'static, Sqlite>,
    project: &Project,
    title: &str,
) -> Result<()> {
    let twin: Option<i64> = sqlx::query_scalar(
        "SELECT number FROM tasks
          WHERE project_id = ?1 AND state <> 'done' AND title = ?2 COLLATE NOCASE LIMIT 1",
    )
    .bind(project.id)
    .bind(title)
    .fetch_optional(&mut **tx)
    .await?;
    match twin {
        Some(number) => Err(Error::conflict(
            "task_exists",
            format!("task {number} is called {title:?} already, and is not done yet. Nothing was saved"),
        )),
        None => Ok(()),
    }
}

async fn write(
    tx: &mut Transaction<'static, Sqlite>,
    caller: &Caller,
    project: &Project,
    number: i64,
    title: &str,
    body: &str,
) -> Result<()> {
    sqlx::query(
        "UPDATE tasks SET title = ?1, body = ?2, written_at = ?3, written_by = ?4, written_via = ?5
          WHERE project_id = ?6 AND number = ?7",
    )
    .bind(title)
    .bind(body)
    .bind(now_ms())
    .bind(caller.user_id)
    .bind(caller.via())
    .bind(project.id)
    .bind(number)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Changes the text for a person, who has to have seen what they change.
pub async fn change(
    app: &App,
    caller: &Caller,
    project: &Project,
    number: i64,
    text: &TaskText,
) -> Result<()> {
    caller.must_steer()?;
    let (title, body) = checked(caller, &text.title, &text.body)?;
    let mut tx = app.db.write().await?;
    let stored: Option<i64> =
        sqlx::query_scalar("SELECT written_at FROM tasks WHERE project_id = ?1 AND number = ?2")
            .bind(project.id)
            .bind(number)
            .fetch_optional(&mut *tx)
            .await?;
    must_be_seen(Some(stored.ok_or_else(|| unknown(number))?), text.written_at)?;
    write(&mut tx, caller, project, number, &title, &body).await?;
    tx.commit().await?;
    app.events.send(caller, Topic::Varkeep, Some(&project.slug));
    Ok(())
}

/// Says how far a task is. An AI also says what came out of it, or why it is
/// open again.
pub async fn progress(
    app: &App,
    caller: &Caller,
    project: &Project,
    number: i64,
    state: TaskState,
    note: Option<&str>,
) -> Result<()> {
    caller.must_write()?;
    let note = note.map(str::trim).unwrap_or_default();
    if note.chars().count() > MAX_NOTE {
        return Err(Error::bad_request(
            "too_long",
            format!("a note has room for {MAX_NOTE} characters; put the rest on a page in the Varchive"),
        ));
    }
    if note.is_empty() && state != TaskState::Doing && caller.token.is_some() {
        return Err(Error::bad_request(
            "no_note",
            format!("say in the `note` of task {number} what you did, or what is in the way"),
        ));
    }
    let mut tx = app.db.write().await?;
    let title: Option<String> = sqlx::query_scalar(
        "UPDATE tasks SET state = ?1, note = ?2, updated_at = ?3, updated_by = ?4, updated_via = ?5
          WHERE project_id = ?6 AND number = ?7 RETURNING title",
    )
    .bind(state)
    .bind(note)
    .bind(now_ms())
    .bind(caller.user_id)
    .bind(caller.via())
    .bind(project.id)
    .bind(number)
    .fetch_optional(&mut *tx)
    .await?;
    let title = title.ok_or_else(|| unknown(number))?;
    if state == TaskState::Done {
        activity::note(&mut tx, caller, Some(project.id), Action::FinishedTask, &title, 1).await?;
    }
    tx.commit().await?;
    app.events.send(caller, Topic::Varkeep, Some(&project.slug));
    Ok(())
}

/// Deletes a task, which only people do. Its number stays empty.
pub async fn remove(app: &App, caller: &Caller, project: &Project, number: i64) -> Result<()> {
    caller.must_steer()?;
    let mut tx = app.db.write().await?;
    let gone = sqlx::query("DELETE FROM tasks WHERE project_id = ?1 AND number = ?2")
        .bind(project.id)
        .bind(number)
        .execute(&mut *tx)
        .await?;
    if gone.rows_affected() == 0 {
        return Err(unknown(number));
    }
    tx.commit().await?;
    app.events.send(caller, Topic::Varkeep, Some(&project.slug));
    Ok(())
}

impl Task {
    /// `- task 3, being worked on: Night boats`.
    pub fn line(&self) -> String {
        let state = if self.state == TaskState::Doing { ", being worked on" } else { "" };
        format!("- task {}{state}: {}", self.number, self.title)
    }

    /// All of it, for the AI that takes it up.
    pub fn told(&self, address: &str) -> String {
        let by = |who: &Option<String>, via: &str| match via {
            "" => who.clone().unwrap_or_else(|| "somebody".into()),
            via => via.to_owned(),
        };
        let mut text = format!(
            "# Task {}: {}\nWritten {} by {}. {address}\n",
            self.number,
            self.title,
            written(self.written_at),
            by(&self.who, &self.via),
        );
        if !self.body.is_empty() {
            text.push_str(&format!("\n{}\n", self.body));
        }
        if !self.note.is_empty() {
            text.push_str(&format!("\nWhat was said about it since: {}\n", self.note));
        }
        let (who, via) = &self.updated_by;
        let (at, who) = (written(self.updated_at), by(who, via));
        text.push_str(&match self.state {
            TaskState::Open => "\nNobody has worked out yet how to do this. Look at the code as it is now, \
                 and if it is more than a small change, plan it here with the person first. Call \
                 `varkeep_update` with `doing` before the first change, because the person watches it, and \
                 with `done` and a note at the end. The skill `taskeep` says more.\n"
                .to_owned(),
            TaskState::Doing => format!(
                "\n{who} began with it {at}. If that was not you, ask the person before you do anything. At \
                 the end, call `varkeep_update` with `done` and a note.\n"
            ),
            TaskState::Done => format!("\nIt is done, says {who}, {at}. There is nothing to do.\n"),
        });
        text
    }
}
