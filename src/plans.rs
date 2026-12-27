//! Plans: what a person wants to have done, as a text whose `- [ ]` lines are
//! steps. An AI works on the steps, and the person watches.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Sqlite, Transaction};

use crate::{
    activity::{self, Action},
    auth::Caller,
    clock::now_ms,
    error::{Error, Result},
    events::Topic,
    projects::Project,
    state::App,
    text::must_be_seen,
    words::words,
};

const MAX_LETTERS: usize = 100_000;
const MAX_STEPS: usize = 300;
const MAX_NOTE: usize = 2_000;

words! {
    PlanState { Draft = "draft", Ready = "ready", Doing = "doing", Done = "done" }

    StepState { Todo = "todo", Doing = "doing", Done = "done", Blocked = "blocked" }
}

#[derive(Debug, FromRow, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase")]
pub struct PlanCard {
    pub id: i64,
    pub title: String,
    pub state: PlanState,
    /// The AI whose draft this is, until a person takes it over.
    pub drafted_via: String,
    pub steps: i64,
    pub done: i64,
    pub blocked: i64,
    /// The step somebody is working on.
    pub doing: Option<String>,
    /// When something last happened to it or its steps.
    pub touched_at: i64,
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub id: i64,
    pub title: String,
    pub state: PlanState,
    /// The AI whose draft this is, until a person takes it over.
    pub drafted_via: String,
    pub body: String,
    /// When its text was last changed, and by whom.
    pub updated_at: i64,
    pub who: Option<String>,
    pub finished_at: Option<i64>,
    pub steps: Vec<Step>,
    pub notes: Vec<PlanNote>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// Stays the same when other steps are added before it.
    pub id: i64,
    /// Which line of the body it is, counted from 0.
    pub line: usize,
    pub text: String,
    pub state: StepState,
    pub note: String,
    pub updated_at: Option<i64>,
    pub who: Option<String>,
    pub via: String,
}

#[derive(Debug, FromRow, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct PlanNote {
    pub id: i64,
    pub text: String,
    pub at: i64,
    pub who: Option<String>,
    pub via: String,
}

/// A plan as a person writes it.
#[derive(Debug, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlanText {
    pub title: String,
    pub body: String,
    /// For a new plan: an AI leaves it alone until it is ready.
    #[serde(default)]
    pub draft: bool,
    /// `updatedAt` of the plan that was changed, or nothing for a new one.
    #[serde(default)]
    pub updated_at: Option<i64>,
}

/// What happened to a step.
#[derive(Debug, Clone)]
pub struct StepChange {
    pub step: i64,
    pub state: StepState,
    pub note: Option<String>,
}

pub async fn list(app: &App, project: &Project) -> Result<Vec<PlanCard>> {
    Ok(sqlx::query_as(
        "SELECT p.id, p.title, p.state, p.drafted_via, COUNT(s.id) AS steps, COALESCE(SUM(s.state = 'done'), 0) AS done,
                COALESCE(SUM(s.state = 'blocked'), 0) AS blocked,
                (SELECT text FROM steps WHERE plan_id = p.id AND state = 'doing'
                  ORDER BY updated_at DESC LIMIT 1) AS doing,
                MAX(p.updated_at, COALESCE(MAX(s.updated_at), 0), COALESCE(p.finished_at, 0),
                    COALESCE((SELECT MAX(at) FROM plan_notes WHERE plan_id = p.id), 0)) AS touched_at
           FROM plans p LEFT JOIN steps s ON s.plan_id = p.id
          WHERE p.project_id = ?1 GROUP BY p.id ORDER BY touched_at DESC",
    )
    .bind(project.id)
    .fetch_all(&app.db.read)
    .await?)
}

fn unknown(id: i64) -> Error {
    Error::not_found("unknown_plan", format!("there is no plan {id} in this project"))
}

pub async fn read(app: &App, project: &Project, id: i64) -> Result<Plan> {
    type Row = (String, PlanState, String, String, i64, Option<String>, Option<i64>);
    let (title, state, drafted_via, body, updated_at, who, finished_at): Row = sqlx::query_as(
        "SELECT p.title, p.state, p.drafted_via, p.body, p.updated_at, u.username, p.finished_at FROM plans p
           LEFT JOIN users u ON u.id = p.updated_by WHERE p.id = ?1 AND p.project_id = ?2",
    )
    .bind(id)
    .bind(project.id)
    .fetch_optional(&app.db.read)
    .await?
    .ok_or_else(|| unknown(id))?;
    type StepRow = (i64, String, StepState, String, Option<i64>, Option<String>, String);
    let rows: Vec<StepRow> = sqlx::query_as(
        "SELECT s.id, s.text, s.state, s.note, s.updated_at, u.username, s.updated_via FROM steps s
           LEFT JOIN users u ON u.id = s.updated_by WHERE s.plan_id = ?1 ORDER BY s.position",
    )
    .bind(id)
    .fetch_all(&app.db.read)
    .await?;
    let steps = rows
        .into_iter()
        .zip(written_steps(&body))
        .map(|((id, text, state, note, updated_at, who, via), written)| Step {
            id,
            line: written.line,
            text,
            state,
            note,
            updated_at,
            who,
            via,
        })
        .collect();
    let notes = sqlx::query_as(
        "SELECT n.id, n.text, n.at, u.username AS who, n.via FROM plan_notes n
           LEFT JOIN users u ON u.id = n.user_id WHERE n.plan_id = ?1 ORDER BY n.at, n.id",
    )
    .bind(id)
    .fetch_all(&app.db.read)
    .await?;
    Ok(Plan { id, title, state, drafted_via, body, updated_at, who, finished_at, steps, notes })
}

/// Adds a plan, or changes the one with this id. Gives its id.
pub async fn save(
    app: &App,
    caller: &Caller,
    project: &Project,
    id: Option<i64>,
    text: &PlanText,
) -> Result<i64> {
    caller.must_steer()?;
    let mut tx = app.db.write().await?;
    let id = store(&mut tx, caller, project.id, id, text).await?;
    tx.commit().await?;
    app.events.send(caller, Topic::Plans, Some(&project.slug));
    Ok(id)
}

/// A plan as an AI drafts it.
#[derive(Debug)]
pub struct Draft {
    /// Its earlier draft that this one replaces, or nothing for a new one.
    pub id: Option<i64>,
    pub title: String,
    pub body: String,
}

/// Puts down what an AI was asked to plan, all of it or nothing. These stay
/// drafts until a person says otherwise, because a plan tells every AI what to
/// do. Gives their ids.
pub async fn draft(app: &App, caller: &Caller, project: &Project, drafts: &[Draft]) -> Result<Vec<i64>> {
    caller.must_write()?;
    let mut tx = app.db.write().await?;
    let mut ids = Vec::with_capacity(drafts.len());
    for draft in drafts {
        let body = untold(&draft.body);
        if written_steps(&body).is_empty() {
            return Err(Error::bad_request(
                "no_steps",
                format!("{:?} has no steps; write each one as a line like `- [ ] Do this`", draft.title),
            ));
        }
        let updated_at = match draft.id {
            Some(id) => Some(replaceable(&mut tx, project, id).await?),
            None => None,
        };
        let text = PlanText { title: draft.title.clone(), body, draft: true, updated_at };
        ids.push(store(&mut tx, caller, project.id, draft.id, &text).await?);
    }
    tx.commit().await?;
    app.events.send(caller, Topic::Plans, Some(&project.slug));
    Ok(ids)
}

/// When the draft of an AI was last changed. Any other plan is a person's.
async fn replaceable(tx: &mut Transaction<'static, Sqlite>, project: &Project, id: i64) -> Result<i64> {
    let (state, drafted_via, updated_at): (PlanState, String, i64) = sqlx::query_as(
        "SELECT state, drafted_via, updated_at FROM plans WHERE id = ?1 AND project_id = ?2",
    )
    .bind(id)
    .bind(project.id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| unknown(id))?;
    if !is_unread(state, &drafted_via) {
        return Err(Error::bad_request(
            "not_a_draft",
            format!("plan {id} belongs to a person by now; propose the change with `suggest`"),
        ));
    }
    Ok(updated_at)
}

/// Whether an AI wrote it and no person has taken it over, so that it does not
/// tell anybody what to do.
fn is_unread(state: PlanState, drafted_via: &str) -> bool {
    state == PlanState::Draft && !drafted_via.is_empty()
}

pub(crate) async fn store(
    tx: &mut Transaction<'static, Sqlite>,
    caller: &Caller,
    project_id: i64,
    id: Option<i64>,
    text: &PlanText,
) -> Result<i64> {
    let title = text.title.trim();
    if title.is_empty() || title.chars().count() > 120 || title.chars().any(char::is_control) {
        return Err(Error::bad_request("invalid_title", "a plan needs a title of 1 to 120 characters"));
    }
    if text.body.chars().count() > MAX_LETTERS {
        return Err(Error::bad_request(
            "too_long",
            format!("a plan has room for {MAX_LETTERS} characters"),
        ));
    }
    let (body, written) = without_ticks(&text.body.replace("\r\n", "\n"));
    if written.len() > MAX_STEPS {
        return Err(Error::bad_request("too_many_steps", format!("a plan has up to {MAX_STEPS} steps")));
    }
    let now = now_ms();
    let id = match id {
        Some(id) => {
            let stored: Option<i64> =
                sqlx::query_scalar("SELECT updated_at FROM plans WHERE id = ?1 AND project_id = ?2")
                    .bind(id)
                    .bind(project_id)
                    .fetch_optional(&mut **tx)
                    .await?;
            must_be_seen(Some(stored.ok_or_else(|| unknown(id))?), text.updated_at)?;
            sqlx::query(
                "UPDATE plans SET title = ?1, body = ?2, updated_at = ?3, updated_by = ?4, drafted_via = ?5
                  WHERE id = ?6",
            )
            .bind(title)
            .bind(&body)
            .bind(now)
            .bind(caller.user_id)
            .bind(caller.via())
            .bind(id)
            .execute(&mut **tx)
            .await?;
            id
        }
        None => {
            let id = sqlx::query(
                "INSERT INTO plans(project_id, title, body, state, created_at, updated_at, updated_by,
                                   drafted_via)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6, ?7)",
            )
            .bind(project_id)
            .bind(title)
            .bind(&body)
            .bind(if text.draft { PlanState::Draft } else { PlanState::Ready })
            .bind(now)
            .bind(caller.user_id)
            .bind(caller.via())
            .execute(&mut **tx)
            .await?
            .last_insert_rowid();
            activity::note(tx, caller, Some(project_id), Action::AddedPlan, title, 1).await?;
            id
        }
    };

    let old: Vec<(i64, String)> =
        sqlx::query_as("SELECT id, text FROM steps WHERE plan_id = ?1 ORDER BY position")
            .bind(id)
            .fetch_all(&mut **tx)
            .await?;
    let texts: Vec<&str> = old.iter().map(|(_, text)| text.as_str()).collect();
    let new: Vec<&str> = written.iter().map(|step| step.text.as_str()).collect();
    let kept = continued(&texts, &new);
    let gone = (0..old.len()).filter(|index| !kept.contains(&Some(*index)));
    for index in gone {
        sqlx::query("DELETE FROM steps WHERE id = ?1").bind(old[index].0).execute(&mut **tx).await?;
    }
    for (position, (step, kept)) in written.iter().zip(&kept).enumerate() {
        let position = i64::try_from(position).unwrap_or(i64::MAX);
        let step_id = match kept {
            Some(index) => {
                sqlx::query("UPDATE steps SET position = ?1, text = ?2 WHERE id = ?3")
                    .bind(position)
                    .bind(&step.text)
                    .bind(old[*index].0)
                    .execute(&mut **tx)
                    .await?;
                old[*index].0
            }
            None => sqlx::query("INSERT INTO steps(plan_id, position, text) VALUES (?1, ?2, ?3)")
                .bind(id)
                .bind(position)
                .bind(&step.text)
                .execute(&mut **tx)
                .await?
                .last_insert_rowid(),
        };
        if step.ticked {
            let change = StepChange { step: step_id, state: StepState::Done, note: None };
            change_step(tx, caller, id, &change).await?;
        }
    }
    // A step that was added to a finished plan opens it again.
    sqlx::query(
        "UPDATE plans SET state = 'doing', finished_at = NULL WHERE id = ?1 AND state = 'done'
            AND EXISTS (SELECT 1 FROM steps WHERE plan_id = ?1 AND state <> 'done')",
    )
    .bind(id)
    .execute(&mut **tx)
    .await?;
    Ok(id)
}

pub async fn remove(app: &App, caller: &Caller, project: &Project, id: i64) -> Result<()> {
    caller.must_steer()?;
    let mut tx = app.db.write().await?;
    let gone = sqlx::query("DELETE FROM plans WHERE id = ?1 AND project_id = ?2")
        .bind(id)
        .bind(project.id)
        .execute(&mut *tx)
        .await?;
    if gone.rows_affected() == 0 {
        return Err(unknown(id));
    }
    sqlx::query("DELETE FROM suggestions WHERE target = 'plan' AND target_id = ?1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    app.events.send(caller, Topic::Plans, Some(&project.slug));
    app.events.send(caller, Topic::Suggestions, None);
    Ok(())
}

/// Whether an AI should begin with it is up to a person, who has to have seen
/// the text as it is: an AI may have written its draft anew meanwhile.
pub async fn set_state(
    app: &App,
    caller: &Caller,
    project: &Project,
    id: i64,
    state: PlanState,
    seen: i64,
) -> Result<()> {
    caller.must_steer()?;
    let mut tx = app.db.write().await?;
    let stored: Option<i64> =
        sqlx::query_scalar("SELECT updated_at FROM plans WHERE id = ?1 AND project_id = ?2")
            .bind(id)
            .bind(project.id)
            .fetch_optional(&mut *tx)
            .await?;
    must_be_seen(Some(stored.ok_or_else(|| unknown(id))?), Some(seen))?;
    sqlx::query(
        "UPDATE plans SET state = ?1, finished_at = CASE WHEN ?1 = 'done' THEN ?2 END, drafted_via = ''
          WHERE id = ?3",
    )
    .bind(state)
    .bind(now_ms())
    .bind(id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    app.events.send(caller, Topic::Plans, Some(&project.slug));
    Ok(())
}

/// Records how far the work is. A plan is done when all of its steps are, or
/// when that is said of one that has none.
pub async fn progress(
    app: &App,
    caller: &Caller,
    project: &Project,
    id: i64,
    changes: &[StepChange],
    note: Option<&str>,
    finished: bool,
) -> Result<Plan> {
    caller.must_write()?;
    let mut tx = app.db.write().await?;
    let plan: Option<(String, PlanState, String)> =
        sqlx::query_as("SELECT title, state, drafted_via FROM plans WHERE id = ?1 AND project_id = ?2")
            .bind(id)
            .bind(project.id)
            .fetch_optional(&mut *tx)
            .await?;
    let (title, before, drafted_via) = plan.ok_or_else(|| unknown(id))?;
    if caller.token.is_some() && is_unread(before, &drafted_via) {
        return Err(Error::bad_request(
            "not_ready",
            format!(
                "an AI drafted plan {id}, and no person has said yet that it is ready; ask them to read it \
                 in the browser and to set it to \"Ready\", and begin after that"
            ),
        ));
    }
    let mut finished_steps = 0;
    for change in changes {
        let was = change_step(&mut tx, caller, id, change).await?;
        if change.state == StepState::Done && was != StepState::Done {
            finished_steps += 1;
        }
    }
    if let Some(note) = note.map(str::trim).filter(|note| !note.is_empty()) {
        sqlx::query(
            "INSERT INTO plan_notes(plan_id, text, at, user_id, via) VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .bind(id)
        .bind(checked_note(note)?)
        .bind(now_ms())
        .bind(caller.user_id)
        .bind(caller.via())
        .execute(&mut *tx)
        .await?;
    }
    if finished_steps > 0 {
        activity::note(&mut tx, caller, Some(project.id), Action::FinishedSteps, &title, finished_steps)
            .await?;
    }
    let (steps, open, begun): (i64, i64, i64) = sqlx::query_as(
        "SELECT COUNT(*), COALESCE(SUM(state <> 'done'), 0), COALESCE(SUM(state <> 'todo'), 0)
           FROM steps WHERE plan_id = ?1",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if finished && open > 0 {
        return Err(Error::bad_request(
            "steps_open",
            "the plan has steps that are not done; mark them first, or say with `blocked` why not",
        ));
    }
    let after = match before {
        _ if finished || (steps > 0 && open == 0 && !changes.is_empty()) => PlanState::Done,
        PlanState::Done if open > 0 => PlanState::Doing,
        PlanState::Draft | PlanState::Ready if begun > 0 => PlanState::Doing,
        state => state,
    };
    if after != before {
        sqlx::query(
            "UPDATE plans SET state = ?1, finished_at = CASE WHEN ?1 = 'done' THEN ?2 END WHERE id = ?3",
        )
        .bind(after)
        .bind(now_ms())
        .bind(id)
        .execute(&mut *tx)
        .await?;
        if after == PlanState::Done {
            activity::note(&mut tx, caller, Some(project.id), Action::FinishedPlan, &title, 1).await?;
        }
    }
    tx.commit().await?;
    app.events.send(caller, Topic::Plans, Some(&project.slug));
    read(app, project, id).await
}

fn checked_note(note: &str) -> Result<&str> {
    if note.chars().count() > MAX_NOTE {
        return Err(Error::bad_request(
            "too_long",
            format!("a note has room for {MAX_NOTE} characters; put the rest on a page in the Varchive"),
        ));
    }
    Ok(note)
}

/// Changes one step and gives the state it was in.
async fn change_step(
    tx: &mut Transaction<'static, Sqlite>,
    caller: &Caller,
    plan_id: i64,
    change: &StepChange,
) -> Result<StepState> {
    let step: Option<(StepState, String)> =
        sqlx::query_as("SELECT state, note FROM steps WHERE id = ?1 AND plan_id = ?2")
            .bind(change.step)
            .bind(plan_id)
            .fetch_optional(&mut **tx)
            .await?;
    let (was, old_note) = step.ok_or_else(|| {
        Error::not_found(
            "unknown_step",
            format!("plan {plan_id} has no step {}; read the plan again", change.step),
        )
    })?;
    let note = match change.note.as_deref().map(str::trim) {
        Some(note) => checked_note(note)?,
        // It said what was in the way, and that is over.
        None if was == StepState::Blocked && change.state != was => "",
        None => old_note.as_str(),
    };
    if was == change.state && note == old_note {
        return Ok(was);
    }
    sqlx::query(
        "UPDATE steps SET state = ?1, note = ?2, updated_at = ?3, updated_by = ?4, updated_via = ?5
          WHERE id = ?6",
    )
    .bind(change.state)
    .bind(note)
    .bind(now_ms())
    .bind(caller.user_id)
    .bind(caller.via())
    .bind(change.step)
    .execute(&mut **tx)
    .await?;
    Ok(was)
}

impl PlanCard {
    pub fn is_unread(&self) -> bool {
        is_unread(self.state, &self.drafted_via)
    }
}

impl Plan {
    pub fn is_unread(&self) -> bool {
        is_unread(self.state, &self.drafted_via)
    }

    /// The text for an AI, with the number and state of each step behind it.
    pub fn told(&self) -> String {
        let mut lines: Vec<String> = self.body.lines().map(ToOwned::to_owned).collect();
        for step in &self.steps {
            let Some(line) = lines.get_mut(step.line) else { continue };
            line.push_str(&format!(" ⟦{} {}", step.id, step.state));
            if !step.note.is_empty() {
                line.push_str(&format!(": {}", step.note.replace(['\n', '⟧'], " ")));
            }
            line.push('⟧');
        }
        lines.join("\n")
    }
}

/// Takes out what `told` added, because an AI quotes what it has read.
pub fn untold(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('⟦') {
        let Some((_, after)) = after.split_once('⟧') else { break };
        plain.push_str(before.trim_end_matches(' '));
        rest = after;
    }
    plain.push_str(rest);
    plain
}

#[derive(Debug, PartialEq)]
struct Written {
    line: usize,
    ticked: bool,
    text: String,
}

/// The steps in a text: list items that begin with a box.
fn written_steps(body: &str) -> Vec<Written> {
    let mut steps = Vec::new();
    let mut fence: Option<&str> = None;
    for (line, text) in body.lines().enumerate() {
        let text = text.trim_start();
        let marker = ["```", "~~~"].into_iter().find(|marker| text.starts_with(marker));
        match (fence, marker) {
            (Some(open), Some(marker)) if open == marker => fence = None,
            (None, Some(marker)) => fence = Some(marker),
            (None, None) => {
                if let Some((ticked, text)) = step_of(text) {
                    steps.push(Written { line, ticked, text: text.to_owned() });
                }
            }
            _ => {}
        }
    }
    steps
}

fn step_of(line: &str) -> Option<(bool, &str)> {
    let digits = line.trim_start_matches(|letter: char| letter.is_ascii_digit());
    let item = if digits.len() < line.len() {
        digits.strip_prefix(['.', ')'])?
    } else {
        line.strip_prefix(['-', '*', '+'])?
    };
    let boxed = item.strip_prefix(' ')?.trim_start();
    let (ticked, text) = match boxed.get(..3)? {
        "[ ]" => (false, &boxed[3..]),
        "[x]" | "[X]" => (true, &boxed[3..]),
        _ => return None,
    };
    let text = text.strip_prefix(' ')?.trim();
    (!text.is_empty()).then_some((ticked, text))
}

/// The text with empty boxes only. How far each step is, is kept on its own.
fn without_ticks(body: &str) -> (String, Vec<Written>) {
    let steps = written_steps(body);
    let ticked: HashSet<usize> = steps.iter().filter(|step| step.ticked).map(|step| step.line).collect();
    let lines: Vec<String> = body
        .lines()
        .enumerate()
        .map(|(line, text)| match ticked.contains(&line) {
            true => text.replacen("[x]", "[ ]", 1).replacen("[X]", "[ ]", 1),
            false => text.to_owned(),
        })
        .collect();
    (lines.join("\n").trim_end().to_owned(), steps)
}

/// Which old step each new one continues. The same text always does. A step
/// between the same neighbours does if most of its words are still there.
/// Anything else is new, so that nobody takes it for done.
fn continued(old: &[&str], new: &[&str]) -> Vec<Option<usize>> {
    let mut used = vec![false; old.len()];
    let mut kept: Vec<Option<usize>> = new
        .iter()
        .map(|text| {
            let index = (0..old.len()).find(|index| !used[*index] && old[*index] == *text)?;
            used[index] = true;
            Some(index)
        })
        .collect();
    let mut next = 0;
    for (position, text) in new.iter().enumerate() {
        if kept[position].is_none() && used.get(next) == Some(&false) && is_reworded(old[next], text) {
            used[next] = true;
            kept[position] = Some(next);
        }
        next = kept[position].map_or(next, |index| index + 1);
    }
    kept
}

fn is_reworded(old: &str, new: &str) -> bool {
    let words = |text: &str| -> HashSet<String> {
        text.split(|letter: char| !letter.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_lowercase)
            .collect()
    };
    let (old, new) = (words(old), words(new));
    old.intersection(&new).count() * 2 > old.len().max(new.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_are_the_boxes_outside_of_code() {
        let body = "# Offline\n\n- [ ] Cache pages\n  - [x] Choose a store\n1. [ ] Test it\n\n```\n- [ ] no\n```\n- [link] no\n- [ ]\n* [X] Ship";
        let steps: Vec<_> =
            written_steps(body).into_iter().map(|step| (step.line, step.ticked, step.text)).collect();
        assert_eq!(
            steps,
            [
                (2, false, "Cache pages".into()),
                (3, true, "Choose a store".into()),
                (4, false, "Test it".into()),
                (11, true, "Ship".into()),
            ]
        );
        let (plain, _) = without_ticks(body);
        assert!(!plain.contains("[x]") && !plain.contains("[X]"), "{plain}");
        assert_eq!(written_steps(&plain).len(), 4);
    }

    #[test]
    fn a_step_is_the_same_after_small_changes_only() {
        let old = ["Choose a store", "Cache the pages", "Test it"];
        // Moved, and one put before.
        assert_eq!(
            continued(&old, &["Read the docs", "Test it", "Choose a store", "Cache the pages"]),
            [None, Some(2), Some(0), Some(1)]
        );
        // Reworded in its place, and one replaced by something else.
        assert_eq!(
            continued(&old, &["Choose a store", "Cache all the pages", "Write the announcement"]),
            [Some(0), Some(1), None]
        );
        // The same text twice stays two steps.
        assert_eq!(continued(&["Test", "Test"], &["Test", "Test"]), [Some(0), Some(1)]);
    }

    #[test]
    fn what_an_ai_quotes_from_a_plan_fits_its_text() {
        assert_eq!(
            untold("- [ ] Cache pages ⟦12 blocked: no key⟧\n- [ ] Test it ⟦13 todo⟧\nEnd"),
            "- [ ] Cache pages\n- [ ] Test it\nEnd"
        );
        assert_eq!(untold("nothing ⟦ here"), "nothing ⟦ here");
    }
}
