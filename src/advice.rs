//! Advice: what an AI noticed about a project, for its people to read. Every
//! piece has a number, so that somebody can say "look into advice 3". Nothing
//! happens before they do.

use std::fmt::Write;

use serde::Serialize;
use sqlx::FromRow;

use crate::{
    activity::{self, Action},
    auth::Caller,
    clock::{now_ms, written},
    error::{Error, Result},
    events::Topic,
    projects::Project,
    state::App,
    varchive::{self, Mentions},
    words::words,
};

const MAX_TITLE: usize = 120;
const MAX_LETTERS: usize = 4_000;
const MAX_PLACES: usize = 12;
/// Nobody reads more than this, and an AI that finds more has not chosen.
const MAX_OPEN: i64 = 30;

words! {
    /// How much a piece of advice matters.
    Weight { Fix = "fix", Improve = "improve", Know = "know" }

    AdviceState { Open = "open", Doing = "doing", Done = "done", Dropped = "dropped" }
}

impl Weight {
    fn in_words(self) -> &'static str {
        match self {
            Self::Fix => "worth fixing",
            Self::Improve => "could be better",
            Self::Know => "good to know",
        }
    }
}

impl AdviceState {
    pub fn is_settled(self) -> bool {
        matches!(self, Self::Done | Self::Dropped)
    }
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase")]
pub struct Advice {
    pub number: i64,
    pub weight: Weight,
    pub title: String,
    pub body: String,
    pub places: Vec<AdvicePlace>,
    /// What the text and the note refer to.
    pub mentions: Mentions,
    pub state: AdviceState,
    /// What came out of it, or why it was dropped.
    pub note: String,
    pub created_at: i64,
    pub who: Option<String>,
    pub via: String,
    pub updated_at: i64,
    /// Who changed its state: a person, and the token they used if it was an AI.
    pub updated_by: (Option<String>, String),
}

/// Something on the map that a piece of advice is about.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct AdvicePlace {
    pub key: String,
    /// What it is called there, or nothing if it is gone.
    pub title: Option<String>,
}

/// A piece as an AI gives it.
#[derive(Debug)]
pub struct Piece {
    /// To change one that is there. One that was settled is open again then.
    pub number: Option<i64>,
    pub weight: Weight,
    pub title: String,
    pub body: String,
    pub places: Vec<String>,
}

#[derive(FromRow)]
struct Row {
    number: i64,
    weight: Weight,
    title: String,
    body: String,
    places: String,
    state: AdviceState,
    note: String,
    created_at: i64,
    who: Option<String>,
    created_via: String,
    updated_at: i64,
    updated_who: Option<String>,
    updated_via: String,
}

/// What is open first, and of that what matters most.
pub async fn list(app: &App, caller: &Caller, project: &Project) -> Result<Vec<Advice>> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT a.number, a.weight, a.title, a.body, a.places, a.state, a.note, a.created_at,
                c.username AS who, a.created_via, a.updated_at, u.username AS updated_who, a.updated_via
           FROM advice a LEFT JOIN users c ON c.id = a.created_by LEFT JOIN users u ON u.id = a.updated_by
          WHERE a.project_id = ?1
          ORDER BY a.state IN ('done', 'dropped'),
                   CASE a.weight WHEN 'fix' THEN 0 WHEN 'improve' THEN 1 ELSE 2 END, a.number",
    )
    .bind(project.id)
    .fetch_all(&app.db.read)
    .await?;
    let texts: Vec<String> = rows.iter().map(|row| format!("{}\n{}", row.body, row.note)).collect();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    let mentions = varchive::mentions_in(app, caller, project, &texts).await?;
    let places: Vec<Vec<String>> =
        rows.iter().map(|row| serde_json::from_str(&row.places)).collect::<Result<_, _>>()?;
    let titles = titles_of(app, project, &places).await?;
    Ok(rows
        .into_iter()
        .zip(mentions)
        .zip(places)
        .map(|((row, mentions), places)| Advice {
            number: row.number,
            weight: row.weight,
            title: row.title,
            body: row.body,
            places: places
                .into_iter()
                .map(|key| AdvicePlace { title: titles.get(&key).cloned(), key })
                .collect(),
            mentions,
            state: row.state,
            note: row.note,
            created_at: row.created_at,
            who: row.who,
            via: row.created_via,
            updated_at: row.updated_at,
            updated_by: (row.updated_who, row.updated_via),
        })
        .collect())
}

/// What the map calls these places now.
async fn titles_of(
    app: &App,
    project: &Project,
    places: &[Vec<String>],
) -> Result<std::collections::HashMap<String, String>> {
    let keys: Vec<&String> = places.iter().flatten().collect();
    let titles: Vec<(String, String)> = sqlx::query_as(
        "SELECT key, CASE WHEN title <> '' THEN title ELSE name END FROM nodes
          WHERE project_id = ?1 AND key IN (SELECT value FROM json_each(?2))
          UNION ALL
         SELECT 'region:' || key, name FROM regions
          WHERE project_id = ?1 AND 'region:' || key IN (SELECT value FROM json_each(?2))",
    )
    .bind(project.id)
    .bind(serde_json::to_string(&keys)?)
    .fetch_all(&app.db.read)
    .await?;
    Ok(titles.into_iter().collect())
}

pub async fn read(app: &App, caller: &Caller, project: &Project, number: i64) -> Result<Advice> {
    let all = list(app, caller, project).await?;
    all.into_iter().find(|advice| advice.number == number).ok_or_else(|| unknown(number))
}

fn unknown(number: i64) -> Error {
    Error::not_found("unknown_advice", format!("there is no advice {number} in this project"))
}

/// Takes in what an AI has to say, all or nothing. Gives the number of each
/// piece, and the places that are not on the map.
pub async fn give(
    app: &App,
    caller: &Caller,
    project: &Project,
    pieces: &[Piece],
) -> Result<(Vec<i64>, Vec<String>)> {
    caller.must_write()?;
    let now = now_ms();
    let mut tx = app.db.write().await?;
    let known: Vec<(i64, String, AdviceState, String)> =
        sqlx::query_as("SELECT number, title, state, note FROM advice WHERE project_id = ?1")
            .bind(project.id)
            .fetch_all(&mut *tx)
            .await?;
    let (mut numbers, mut strangers) = (Vec::new(), Vec::new());
    for piece in pieces {
        let title = piece.title.trim().trim_end_matches('.');
        let body = piece.body.replace("\r\n", "\n");
        let body = body.trim();
        if title.is_empty() || title.chars().count() > MAX_TITLE || title.chars().any(char::is_control) {
            return Err(Error::bad_request(
                "invalid_title",
                format!("a piece of advice needs a title of 1 to {MAX_TITLE} characters: {title:?}"),
            ));
        }
        if body.is_empty() || body.chars().count() > MAX_LETTERS {
            return Err(Error::bad_request(
                "invalid_text",
                format!("say in up to {MAX_LETTERS} characters what is behind {title:?}"),
            ));
        }
        let twin = known.iter().find(|(number, other, ..)| {
            Some(*number) != piece.number && other.to_lowercase() == title.to_lowercase()
        });
        if let Some((number, _, state, note)) = twin {
            let why = if note.is_empty() { String::new() } else { format!(" ({note})") };
            return Err(Error::conflict(
                "advice_exists",
                format!(
                    "advice {number} says {title:?} already, and is {state}{why}; leave it out, or pass \
                     `number: {number}` if there is something new about it. Nothing was saved"
                ),
            ));
        }
        let mut places = Vec::new();
        for place in piece.places.iter().take(MAX_PLACES) {
            match place_on_map(&mut tx, project.id, place).await? {
                Some(key) if !places.contains(&key) => places.push(key),
                Some(_) => {}
                None => strangers.push(place.trim().to_owned()),
            }
        }
        let places = serde_json::to_string(&places)?;
        let number = match piece.number {
            Some(number) => {
                let changed = sqlx::query(
                    "UPDATE advice SET weight = ?1, title = ?2, body = ?3, places = ?4,
                            note = CASE WHEN state IN ('done', 'dropped') THEN '' ELSE note END,
                            state = CASE WHEN state IN ('done', 'dropped') THEN 'open' ELSE state END,
                            updated_at = ?5, updated_by = ?6, updated_via = ?7
                      WHERE project_id = ?8 AND number = ?9",
                )
                .bind(piece.weight)
                .bind(title)
                .bind(body)
                .bind(places)
                .bind(now)
                .bind(caller.user_id)
                .bind(caller.via())
                .bind(project.id)
                .bind(number)
                .execute(&mut *tx)
                .await?;
                if changed.rows_affected() == 0 {
                    return Err(unknown(number));
                }
                number
            }
            None => {
                let number: i64 = sqlx::query_scalar(
                    "UPDATE projects SET advice = advice + 1 WHERE id = ?1 RETURNING advice",
                )
                .bind(project.id)
                .fetch_one(&mut *tx)
                .await?;
                sqlx::query(
                    "INSERT INTO advice(project_id, number, weight, title, body, places, created_at, created_by,
                                        created_via, updated_at, updated_by, updated_via)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?7, ?8, ?9)",
                )
                .bind(project.id)
                .bind(number)
                .bind(piece.weight)
                .bind(title)
                .bind(body)
                .bind(places)
                .bind(now)
                .bind(caller.user_id)
                .bind(caller.via())
                .execute(&mut *tx)
                .await?;
                number
            }
        };
        numbers.push(number);
    }
    let open: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM advice WHERE project_id = ?1 AND state IN ('open', 'doing')",
    )
    .bind(project.id)
    .fetch_one(&mut *tx)
    .await?;
    if open > MAX_OPEN {
        return Err(Error::bad_request(
            "too_much_advice",
            format!(
                "that would leave {open} pieces open, and nobody reads that; choose what matters most"
            ),
        ));
    }
    let count = i64::try_from(numbers.len()).unwrap_or(i64::MAX);
    activity::note(&mut tx, caller, Some(project.id), Action::Advised, "", count).await?;
    tx.commit().await?;
    app.events.send(caller, Topic::Advice, Some(&project.slug));
    Ok((numbers, strangers))
}

/// The key of a file, a name or a region, however an AI has written it.
async fn place_on_map(
    tx: &mut sqlx::Transaction<'static, sqlx::Sqlite>,
    project_id: i64,
    place: &str,
) -> Result<Option<String>> {
    let place = place.trim().trim_matches('`').trim_start_matches("./").trim_end_matches('/');
    Ok(sqlx::query_scalar(
        "SELECT key FROM nodes WHERE project_id = ?1 AND key = ?2
          UNION ALL
         SELECT 'region:' || key FROM regions
          WHERE project_id = ?1 AND (key = ?3 OR name = ?3 COLLATE NOCASE) LIMIT 1",
    )
    .bind(project_id)
    .bind(place)
    .bind(place.trim_start_matches("region:"))
    .fetch_optional(&mut **tx)
    .await?)
}

/// Says how far a piece is. One that is settled needs a word on why, unless a
/// person does it, who may keep that to themselves.
pub async fn change(
    app: &App,
    caller: &Caller,
    project: &Project,
    number: i64,
    state: AdviceState,
    note: Option<&str>,
) -> Result<()> {
    caller.must_write()?;
    let note = note.map(str::trim).unwrap_or_default();
    if note.chars().count() > MAX_LETTERS {
        return Err(Error::bad_request(
            "too_long",
            format!("a note has room for {MAX_LETTERS} characters"),
        ));
    }
    if note.is_empty() && state.is_settled() && caller.token.is_some() {
        return Err(Error::bad_request(
            "no_reason",
            format!("say in the `note` of advice {number} what you did, or why nothing is to be done"),
        ));
    }
    let mut tx = app.db.write().await?;
    let title: Option<String> = sqlx::query_scalar(
        "UPDATE advice SET state = ?1, note = ?2, updated_at = ?3, updated_by = ?4, updated_via = ?5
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
    let action = match state {
        AdviceState::Done => Some(Action::FollowedAdvice),
        AdviceState::Dropped => Some(Action::DroppedAdvice),
        AdviceState::Open | AdviceState::Doing => None,
    };
    if let Some(action) = action {
        activity::note(&mut tx, caller, Some(project.id), action, &title, 1).await?;
    }
    tx.commit().await?;
    app.events.send(caller, Topic::Advice, Some(&project.slug));
    Ok(())
}

/// Deletes a piece, which only people do. Its number stays empty.
pub async fn remove(app: &App, caller: &Caller, project: &Project, number: i64) -> Result<()> {
    caller.must_steer()?;
    let mut tx = app.db.write().await?;
    let gone = sqlx::query("DELETE FROM advice WHERE project_id = ?1 AND number = ?2")
        .bind(project.id)
        .bind(number)
        .execute(&mut *tx)
        .await?;
    if gone.rows_affected() == 0 {
        return Err(unknown(number));
    }
    tx.commit().await?;
    app.events.send(caller, Topic::Advice, Some(&project.slug));
    Ok(())
}

impl Advice {
    /// `- advice 3, worth fixing: Keep the data folder out of git`.
    pub fn line(&self) -> String {
        let state = match self.state {
            AdviceState::Open => self.weight.in_words().to_owned(),
            AdviceState::Doing => format!("{}, being worked on", self.weight.in_words()),
            state => state.to_string(),
        };
        let mut line = format!("- advice {}, {state}: {}", self.number, self.title);
        if self.state.is_settled() && !self.note.is_empty() {
            let _ = write!(line, ". {}", self.note.replace('\n', " "));
        }
        line
    }

    /// All of it, for the AI that looks into it.
    pub fn told(&self, address: &str) -> String {
        let by = if self.via.is_empty() { self.who.as_deref().unwrap_or("somebody") } else { &self.via };
        let mut text = format!(
            "# Advice {}: {}\n{}, {}. Given {} by {by}. {address}\n\n{}\n",
            self.number,
            self.title,
            self.weight.in_words(),
            self.state,
            written(self.created_at),
            self.body,
        );
        if !self.places.is_empty() {
            text.push_str("\nIt is about:\n");
            for place in &self.places {
                let title = place.title.as_deref().unwrap_or("not on the map any more");
                let _ = writeln!(text, "- {} ({title})", place.key);
            }
        }
        if !self.note.is_empty() {
            let _ = write!(text, "\nWhat was said about it since: {}\n", self.note);
        }
        text
    }
}
