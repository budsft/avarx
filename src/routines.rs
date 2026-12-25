//! Routines: the same work in many projects, such as a daily look at security
//! alerts. An AI makes the round when it is asked to, and reports on every
//! project. Avarx itself does nothing on its own and holds no key to anything.

use std::{collections::HashMap, fmt::Write};

use jiff::{Timestamp, ToSpan, tz::TimeZone};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Sqlite, Transaction};

use crate::{
    activity::{self, Action},
    auth::Caller,
    clock::{DAY, now_ms, written},
    error::{Error, Result},
    events::Topic,
    projects::{self, free_slug},
    state::App,
    text::must_be_seen,
    words::words,
};

const MAX_LETTERS: usize = 40_000;
const MAX_SUMMARY: usize = 1_500;
const MAX_LINKS: usize = 10;
/// How many runs the reports page shows next to each other.
const SHOWN_RUNS: i64 = 14;
/// A run that was broken off longer ago begins anew.
const CONTINUES_FOR: i64 = 2 * DAY;

words! {
    /// How often a routine is due.
    Every { Day = "day", Week = "week", Month = "month", Asked = "asked" }

    ResultState {
        Waiting = "waiting",
        Fine = "fine",
        Fixed = "fixed",
        Attention = "attention",
        Skipped = "skipped",
    }
}

/// A routine as a person writes it.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RoutineText {
    pub name: String,
    pub body: String,
    pub every: Every,
    pub enabled: bool,
    /// The slugs of the projects it is for, or nothing for all of them.
    pub projects: Option<Vec<String>>,
    /// When it was last changed. Saving sends back what was read.
    pub updated_at: Option<i64>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase")]
pub struct RoutineCard {
    pub slug: String,
    pub name: String,
    pub every: Every,
    pub enabled: bool,
    pub is_due: bool,
}

#[derive(Debug, Clone, FromRow, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: i64,
    pub started_at: i64,
    /// Nothing while an AI is at it, or if it was broken off.
    pub finished_at: Option<i64>,
    pub who: Option<String>,
    pub via: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct ReportLink {
    pub title: String,
    pub url: String,
}

/// What came out of one run in one project.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase")]
pub struct RunResult {
    pub id: i64,
    pub run: i64,
    /// Slug and name.
    pub project: (String, String),
    pub state: ResultState,
    pub summary: String,
    pub links: Vec<ReportLink>,
    pub at: Option<i64>,
    /// When a person said that they have dealt with it.
    pub settled_at: Option<i64>,
}

/// A routine with its last runs, the newest last, and all of their results.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Report {
    pub routine: RoutineCard,
    pub runs: Vec<Run>,
    pub results: Vec<RunResult>,
}

/// Something in a project that an AI could not settle.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Attention {
    pub result: RunResult,
    /// Slug and name.
    pub routine: (String, String),
}

/// What an AI says about one project.
#[derive(Debug)]
pub struct Finding {
    pub project: String,
    pub state: ResultState,
    pub summary: String,
    pub links: Vec<ReportLink>,
}

#[derive(FromRow)]
struct RoutineRow {
    id: i64,
    slug: String,
    name: String,
    body: String,
    every: Every,
    enabled: bool,
    all_projects: bool,
    updated_at: i64,
    last_run_at: Option<i64>,
}

const COLUMNS: &str = "id, slug, name, body, every, enabled, all_projects, updated_at,
    (SELECT MAX(started_at) FROM runs WHERE routine_id = routines.id) AS last_run_at";

impl RoutineRow {
    fn card(&self) -> RoutineCard {
        RoutineCard {
            slug: self.slug.clone(),
            name: self.name.clone(),
            every: self.every,
            enabled: self.enabled,
            is_due: self.enabled && is_due(self.every, self.last_run_at, now_ms(), &TimeZone::system()),
        }
    }
}

/// By the calendar: what ran yesterday evening is due again this morning.
fn is_due(every: Every, last: Option<i64>, now: i64, zone: &TimeZone) -> bool {
    let date = |ms: i64| {
        Timestamp::from_millisecond(ms).ok().map(|at| at.to_zoned_datetime(zone.clone()).date())
    };
    if every == Every::Asked {
        return false;
    }
    let Some(last) = last else { return true };
    let (Some(last), Some(today)) = (date(last), date(now)) else { return false };
    let next = match every {
        Every::Day => last.checked_add(1.day()),
        Every::Week => last.checked_add(7.days()),
        Every::Month | Every::Asked => last.checked_add(1.month()),
    };
    next.is_ok_and(|next| next <= today)
}

async fn rows(app: &App, caller: &Caller) -> Result<Vec<RoutineRow>> {
    let query =
        format!("SELECT {COLUMNS} FROM routines WHERE workspace_id = ?1 ORDER BY name COLLATE NOCASE");
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(caller.workspace_id)
        .fetch_all(&app.db.read)
        .await?)
}

/// The routine by its address or name.
async fn find(app: &App, caller: &Caller, name: &str) -> Result<RoutineRow> {
    let name = name.trim();
    let all = rows(app, caller).await?;
    let known: Vec<_> = all.iter().map(|routine| format!("`{}`", routine.slug)).collect();
    let known = known.join(", ");
    all.into_iter()
        .find(|routine| routine.slug == name || routine.name.eq_ignore_ascii_case(name))
        .ok_or_else(|| {
            Error::not_found(
                "unknown_routine",
                format!("there is no routine {name:?}; there are: {known}"),
            )
        })
}

pub(crate) async fn id_and_body(
    app: &App,
    caller: &Caller,
    name: &str,
) -> Result<(i64, String, String)> {
    let row = find(app, caller, name).await?;
    Ok((row.id, row.name, row.body))
}

/// All routines, and when each of them ran last.
pub async fn list(app: &App, caller: &Caller) -> Result<Vec<(RoutineCard, Option<i64>)>> {
    Ok(rows(app, caller).await?.iter().map(|row| (row.card(), row.last_run_at)).collect())
}

pub async fn read(app: &App, caller: &Caller, name: &str) -> Result<RoutineText> {
    let row = find(app, caller, name).await?;
    let projects = if row.all_projects {
        None
    } else {
        let slugs = sqlx::query_scalar(
            "SELECT p.slug FROM routine_projects r JOIN projects p ON p.id = r.project_id
              WHERE r.routine_id = ?1 ORDER BY p.name COLLATE NOCASE",
        )
        .bind(row.id)
        .fetch_all(&app.db.read)
        .await?;
        Some(slugs)
    };
    Ok(RoutineText {
        name: row.name,
        body: row.body,
        every: row.every,
        enabled: row.enabled,
        projects,
        updated_at: Some(row.updated_at),
    })
}

/// Adds a routine, or changes the one at this address. Gives its address.
pub async fn save(app: &App, caller: &Caller, name: Option<&str>, text: &RoutineText) -> Result<String> {
    caller.must_steer()?;
    let id = match name {
        Some(name) => Some(find(app, caller, name).await?.id),
        None => None,
    };
    let mut tx = app.db.write().await?;
    let slug = store(&mut tx, caller, id, text).await?;
    tx.commit().await?;
    app.events.send(caller, Topic::Routines, None);
    Ok(slug)
}

pub(crate) async fn store(
    tx: &mut Transaction<'static, Sqlite>,
    caller: &Caller,
    id: Option<i64>,
    text: &RoutineText,
) -> Result<String> {
    let invalid = |message: &str| Error::bad_request("invalid_routine", message);
    let name = text.name.trim();
    if name.is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control) {
        return Err(invalid("a routine needs a name of 1 to 80 characters"));
    }
    let body = text.body.replace("\r\n", "\n");
    let body = body.trim();
    if body.is_empty() || body.chars().count() > MAX_LETTERS {
        return Err(invalid("say in up to 40,000 characters what an AI should do in each project"));
    }
    let now = now_ms();
    let (id, slug) = match id {
        Some(id) => {
            let (stored, slug): (i64, String) =
                sqlx::query_as("SELECT updated_at, slug FROM routines WHERE id = ?1")
                    .bind(id)
                    .fetch_one(&mut **tx)
                    .await?;
            must_be_seen(Some(stored), text.updated_at)?;
            sqlx::query(
                "UPDATE routines SET name = ?1, body = ?2, every = ?3, enabled = ?4, all_projects = ?5,
                        updated_at = ?6, updated_by = ?7 WHERE id = ?8",
            )
            .bind(name)
            .bind(body)
            .bind(text.every)
            .bind(text.enabled)
            .bind(text.projects.is_none())
            .bind(now)
            .bind(caller.user_id)
            .bind(id)
            .execute(&mut **tx)
            .await?;
            (id, slug)
        }
        None => {
            let taken: Vec<String> =
                sqlx::query_scalar("SELECT slug FROM routines WHERE workspace_id = ?1")
                    .bind(caller.workspace_id)
                    .fetch_all(&mut **tx)
                    .await?;
            let slug = free_slug(name, "routine", |slug| {
                slug == "new" || taken.iter().any(|other| other == slug)
            });
            let id = sqlx::query(
                "INSERT INTO routines(workspace_id, slug, name, body, every, enabled, all_projects, created_at,
                                      updated_at, updated_by)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9)",
            )
            .bind(caller.workspace_id)
            .bind(&slug)
            .bind(name)
            .bind(body)
            .bind(text.every)
            .bind(text.enabled)
            .bind(text.projects.is_none())
            .bind(now)
            .bind(caller.user_id)
            .execute(&mut **tx)
            .await?
            .last_insert_rowid();
            (id, slug)
        }
    };
    sqlx::query("DELETE FROM routine_projects WHERE routine_id = ?1")
        .bind(id)
        .execute(&mut **tx)
        .await?;
    if let Some(slugs) = &text.projects {
        let added = sqlx::query(
            "INSERT INTO routine_projects(routine_id, project_id)
             SELECT ?1, id FROM projects WHERE workspace_id = ?2
                AND slug IN (SELECT value FROM json_each(?3))",
        )
        .bind(id)
        .bind(caller.workspace_id)
        .bind(serde_json::to_string(slugs)?)
        .execute(&mut **tx)
        .await?;
        if added.rows_affected() == 0 {
            return Err(invalid("choose at least one project, or all of them"));
        }
    }
    activity::note(tx, caller, None, Action::ChangedRoutine, name, 1).await?;
    Ok(slug)
}

/// Changes only what an AI is told to do.
pub(crate) async fn store_body(
    tx: &mut Transaction<'static, Sqlite>,
    caller: &Caller,
    id: i64,
    body: &str,
) -> Result<()> {
    let (name, every, enabled, all_projects, updated_at): (String, Every, bool, bool, i64) =
        sqlx::query_as(
            "SELECT name, every, enabled, all_projects, updated_at FROM routines WHERE id = ?1",
        )
        .bind(id)
        .fetch_one(&mut **tx)
        .await?;
    let projects = if all_projects {
        None
    } else {
        let slugs = sqlx::query_scalar(
            "SELECT p.slug FROM routine_projects r JOIN projects p ON p.id = r.project_id
              WHERE r.routine_id = ?1",
        );
        Some(slugs.bind(id).fetch_all(&mut **tx).await?)
    };
    let body = body.to_owned();
    let text = RoutineText { name, body, every, enabled, projects, updated_at: Some(updated_at) };
    store(tx, caller, Some(id), &text).await?;
    Ok(())
}

pub async fn remove(app: &App, caller: &Caller, name: &str) -> Result<()> {
    caller.must_steer()?;
    let id = find(app, caller, name).await?.id;
    let mut tx = app.db.write().await?;
    sqlx::query("DELETE FROM routines WHERE id = ?1").bind(id).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM suggestions WHERE target = 'routine' AND target_id = ?1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    app.events.send(caller, Topic::Routines, None);
    app.events.send(caller, Topic::Suggestions, None);
    Ok(())
}

/// Begins a run, or goes on with one that was broken off. Gives the AI all it
/// needs for the round.
pub async fn start(app: &App, caller: &Caller, name: &str) -> Result<String> {
    caller.must_write()?;
    let routine = find(app, caller, name).await?;
    let now = now_ms();
    let mut tx = app.db.write().await?;
    let unfinished: Option<(i64, i64)> = sqlx::query_as(
        "SELECT id, started_at FROM runs WHERE routine_id = ?1 AND finished_at IS NULL
          ORDER BY started_at DESC LIMIT 1",
    )
    .bind(routine.id)
    .fetch_optional(&mut *tx)
    .await?;
    let unfinished = unfinished.filter(|(_, started_at)| now - started_at < CONTINUES_FOR);
    let (run, started_at) = match unfinished {
        Some(run) => run,
        None => {
            break_off(&mut tx, routine.id, now).await?;
            let run = sqlx::query(
                "INSERT INTO runs(routine_id, started_at, user_id, via) VALUES (?1, ?2, ?3, ?4)",
            )
            .bind(routine.id)
            .bind(now)
            .bind(caller.user_id)
            .bind(caller.via())
            .execute(&mut *tx)
            .await?
            .last_insert_rowid();
            let added = sqlx::query(
                "INSERT INTO results(run_id, project_id)
                 SELECT ?1, p.id FROM projects p WHERE p.workspace_id = ?2
                    AND (?3 OR p.id IN (SELECT project_id FROM routine_projects WHERE routine_id = ?4))",
            )
            .bind(run)
            .bind(caller.workspace_id)
            .bind(routine.all_projects)
            .bind(routine.id)
            .execute(&mut *tx)
            .await?;
            if added.rows_affected() == 0 {
                return Err(Error::bad_request("no_projects", "this routine has no project to look at"));
            }
            (run, now)
        }
    };
    tx.commit().await?;
    app.events.send(caller, Topic::Routines, None);

    let mut text = format!("# {}\nRun {run}, begun {}.", routine.name, written(started_at));
    if unfinished.is_some() {
        text.push_str(" It was broken off, and goes on with the projects that have no report yet.");
    }
    let _ = write!(text, "\n\n## What to do in each project\n\n{}\n\n## Projects\n\n", routine.body);
    text.push_str(&left_to_do(app, caller, routine.id, run).await?);
    text.push_str(
        "\nReport each project with `routine_report` and this run as soon as you are done with it.\n",
    );
    Ok(text)
}

/// Ends what nobody will go on with.
async fn break_off(tx: &mut Transaction<'static, Sqlite>, routine_id: i64, now: i64) -> Result<()> {
    sqlx::query(
        "UPDATE results SET state = 'skipped', summary = 'The run was broken off before this project.', at = ?1
          WHERE state = 'waiting' AND run_id IN
                (SELECT id FROM runs WHERE routine_id = ?2 AND finished_at IS NULL)",
    )
    .bind(now)
    .bind(routine_id)
    .execute(&mut **tx)
    .await?;
    sqlx::query("UPDATE runs SET finished_at = ?1 WHERE routine_id = ?2 AND finished_at IS NULL")
        .bind(now)
        .bind(routine_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// The projects without a report, with where they are and what was said last.
async fn left_to_do(app: &App, caller: &Caller, routine_id: i64, run: i64) -> Result<String> {
    let waiting: Vec<(i64, String, String, String)> = sqlx::query_as(
        "SELECT p.id, p.slug, p.name, p.repo_url FROM results r JOIN projects p ON p.id = r.project_id
          WHERE r.run_id = ?1 AND r.state = 'waiting' ORDER BY p.name COLLATE NOCASE",
    )
    .bind(run)
    .fetch_all(&app.db.read)
    .await?;
    let mut text = String::new();
    for (id, slug, name, repo) in waiting {
        let folder = projects::folder_of(app, caller, id).await?;
        let _ = write!(text, "- `{slug}`, {name}: ");
        let _ = match &folder {
            Some(folder) => write!(text, "{folder}"),
            None => write!(text, "no folder known on this computer"),
        };
        if !repo.is_empty() {
            let _ = write!(text, ", {repo}");
        }
        let last: Option<(ResultState, String, i64)> = sqlx::query_as(
            "SELECT r.state, r.summary, r.at FROM results r JOIN runs u ON u.id = r.run_id
              WHERE u.routine_id = ?1 AND r.project_id = ?2 AND r.state IN ('fine', 'fixed', 'attention')
              ORDER BY r.at DESC LIMIT 1",
        )
        .bind(routine_id)
        .bind(id)
        .fetch_optional(&app.db.read)
        .await?;
        if let Some((state, summary, at)) = last {
            let _ = write!(text, ". Last time ({}) {state}: {summary}", written(at));
        }
        text.push('\n');
    }
    Ok(text)
}

/// Takes in what was found, and gives what is left to do. Nothing if all
/// projects have a report.
pub async fn report(
    app: &App,
    caller: &Caller,
    run: i64,
    findings: &[Finding],
) -> Result<Option<String>> {
    caller.must_write()?;
    let mut tx = app.db.write().await?;
    let routine: Option<(i64, String)> = sqlx::query_as(
        "SELECT t.id, t.name FROM runs r JOIN routines t ON t.id = r.routine_id
          WHERE r.id = ?1 AND t.workspace_id = ?2",
    )
    .bind(run)
    .bind(caller.workspace_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (routine_id, name) = routine.ok_or_else(|| {
        Error::not_found("unknown_run", format!("there is no run {run}; `routine_start` begins one"))
    })?;
    let now = now_ms();
    for finding in findings {
        let summary = finding.summary.trim();
        if summary.is_empty() || summary.chars().count() > MAX_SUMMARY {
            return Err(Error::bad_request(
                "invalid_summary",
                format!("say in up to {MAX_SUMMARY} characters what you found in {}", finding.project),
            ));
        }
        let is_web =
            |link: &ReportLink| link.url.starts_with("https://") || link.url.starts_with("http://");
        if finding.links.len() > MAX_LINKS || !finding.links.iter().all(is_web) {
            return Err(Error::bad_request(
                "invalid_links",
                format!("up to {MAX_LINKS} links are possible, and each has to begin with https://"),
            ));
        }
        let project_id: Option<i64> = sqlx::query_scalar(
            "UPDATE results SET state = ?1, summary = ?2, links = ?3, at = ?4, settled_at = NULL
              WHERE run_id = ?5 AND project_id =
                    (SELECT id FROM projects WHERE workspace_id = ?6 AND slug = ?7) RETURNING project_id",
        )
        .bind(finding.state)
        .bind(summary)
        .bind(serde_json::to_string(&finding.links)?)
        .bind(now)
        .bind(run)
        .bind(caller.workspace_id)
        .bind(finding.project.trim())
        .fetch_optional(&mut *tx)
        .await?;
        let project_id = project_id.ok_or_else(|| {
            Error::not_found(
                "unknown_project",
                format!("{:?} is not one of the projects of run {run}", finding.project),
            )
        })?;
        activity::note(&mut tx, caller, Some(project_id), Action::Reported, &name, 1).await?;
    }
    let left: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM results WHERE run_id = ?1 AND state = 'waiting'")
            .bind(run)
            .fetch_one(&mut *tx)
            .await?;
    if left == 0 {
        sqlx::query("UPDATE runs SET finished_at = ?1 WHERE id = ?2 AND finished_at IS NULL")
            .bind(now)
            .bind(run)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    app.events.send(caller, Topic::Routines, None);
    if left == 0 {
        return Ok(None);
    }
    Ok(Some(left_to_do(app, caller, routine_id, run).await?))
}

#[derive(FromRow)]
struct ResultRow {
    id: i64,
    run_id: i64,
    slug: String,
    name: String,
    state: ResultState,
    summary: String,
    links: String,
    at: Option<i64>,
    settled_at: Option<i64>,
}

impl ResultRow {
    fn result(self) -> Result<RunResult> {
        Ok(RunResult {
            id: self.id,
            run: self.run_id,
            project: (self.slug, self.name),
            state: self.state,
            summary: self.summary,
            links: serde_json::from_str(&self.links)?,
            at: self.at,
            settled_at: self.settled_at,
        })
    }
}

async fn report_on(app: &App, routine: &RoutineRow) -> Result<Report> {
    let mut runs: Vec<Run> = sqlx::query_as(
        "SELECT r.id, r.started_at, r.finished_at, u.username AS who, r.via FROM runs r
           LEFT JOIN users u ON u.id = r.user_id WHERE r.routine_id = ?1 ORDER BY r.id DESC LIMIT ?2",
    )
    .bind(routine.id)
    .bind(SHOWN_RUNS)
    .fetch_all(&app.db.read)
    .await?;
    runs.reverse();
    let results: Vec<ResultRow> = sqlx::query_as(
        "SELECT r.id, r.run_id, p.slug, p.name, r.state, r.summary, r.links, r.at, r.settled_at
           FROM results r JOIN runs u ON u.id = r.run_id JOIN projects p ON p.id = r.project_id
          WHERE u.routine_id = ?1 AND r.run_id >= ?2 ORDER BY p.name COLLATE NOCASE, r.run_id",
    )
    .bind(routine.id)
    .bind(runs.first().map(|run| run.id))
    .fetch_all(&app.db.read)
    .await?;
    let results = results.into_iter().map(ResultRow::result).collect::<Result<_>>()?;
    Ok(Report { routine: routine.card(), runs, results })
}

/// Every routine with what came out of it lately.
pub async fn reports(app: &App, caller: &Caller) -> Result<Vec<Report>> {
    let mut reports = Vec::new();
    for routine in rows(app, caller).await? {
        reports.push(report_on(app, &routine).await?);
    }
    Ok(reports)
}

pub async fn report_of(app: &App, caller: &Caller, name: &str) -> Result<Report> {
    let routine = find(app, caller, name).await?;
    report_on(app, &routine).await
}

/// What a person still has to deal with. A later run of the same routine has
/// the last word on a project.
pub async fn attention(app: &App, caller: &Caller) -> Result<Vec<Attention>> {
    let rows: Vec<ResultRow> = sqlx::query_as(
        "SELECT r.id, r.run_id, p.slug, p.name, r.state, r.summary, r.links, r.at, r.settled_at
           FROM results r JOIN runs u ON u.id = r.run_id JOIN routines t ON t.id = u.routine_id
           JOIN projects p ON p.id = r.project_id
          WHERE t.workspace_id = ?1 AND r.state = 'attention' AND r.settled_at IS NULL
            AND NOT EXISTS (
                SELECT 1 FROM results later JOIN runs w ON w.id = later.run_id
                 WHERE w.routine_id = u.routine_id AND later.project_id = r.project_id AND w.id > u.id
                   AND later.state IN ('fine', 'fixed', 'attention'))
          ORDER BY r.at DESC",
    )
    .bind(caller.workspace_id)
    .fetch_all(&app.db.read)
    .await?;
    let routines: HashMap<i64, (String, String)> = sqlx::query_as::<_, (i64, String, String)>(
        "SELECT r.id, t.slug, t.name FROM runs r JOIN routines t ON t.id = r.routine_id
          WHERE t.workspace_id = ?1",
    )
    .bind(caller.workspace_id)
    .fetch_all(&app.db.read)
    .await?
    .into_iter()
    .map(|(run, slug, name)| (run, (slug, name)))
    .collect();
    rows.into_iter()
        .map(|row| {
            let routine = routines.get(&row.run_id).cloned().unwrap_or_default();
            Ok(Attention { result: row.result()?, routine })
        })
        .collect()
}

/// A person has dealt with something, or has not after all.
pub async fn settle(app: &App, caller: &Caller, result: i64, is_settled: bool) -> Result<()> {
    caller.must_write()?;
    let mut tx = app.db.write().await?;
    let changed = sqlx::query(
        "UPDATE results SET settled_at = ?1 WHERE id = ?2 AND run_id IN
            (SELECT r.id FROM runs r JOIN routines t ON t.id = r.routine_id WHERE t.workspace_id = ?3)",
    )
    .bind(is_settled.then(now_ms))
    .bind(result)
    .bind(caller.workspace_id)
    .execute(&mut *tx)
    .await?;
    if changed.rows_affected() == 0 {
        return Err(Error::not_found("unknown_result", "this report does not exist any more"));
    }
    tx.commit().await?;
    app.events.send(caller, Topic::Routines, None);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_routine_is_due_by_the_calendar() {
        let zone = TimeZone::get("Europe/Berlin").unwrap();
        let at = |text: &str| text.parse::<Timestamp>().unwrap().as_millisecond();
        // Half past midnight in Berlin, and still the day before in London.
        let now = at("2026-12-24T23:30:00Z");
        for (every, last, expected) in [
            (Every::Day, None, true),
            (Every::Day, Some("2026-12-24T22:30:00Z"), true),
            (Every::Day, Some("2026-12-24T23:10:00Z"), false),
            (Every::Week, Some("2026-12-18T08:00:00Z"), true),
            (Every::Week, Some("2026-12-19T08:00:00Z"), false),
            (Every::Month, Some("2026-11-25T08:00:00Z"), true),
            (Every::Month, Some("2026-11-26T08:00:00Z"), false),
            (Every::Asked, None, false),
        ] {
            assert_eq!(is_due(every, last.map(at), now, &zone), expected, "{every} {last:?}");
        }
    }
}
