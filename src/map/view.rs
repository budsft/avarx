//! A whole map for the web app. Names and links come as rows without keys,
//! because there are thousands of them.

use serde::Serialize;

use super::{Origin, State};
use crate::{error::Result, projects::Project, state::App};

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct MapView {
    pub regions: Vec<RegionView>,
    pub places: Vec<PlaceView>,
    pub names: Vec<NameRow>,
    pub links: Vec<LinkRow>,
}

#[derive(Debug, sqlx::FromRow, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts", rename = "MapRegion"))]
pub struct RegionView {
    pub id: i64,
    pub key: String,
    pub name: String,
    pub summary: String,
    pub origin: Origin,
    pub tone: i64,
    pub x: f64,
    pub y: f64,
    pub r: f64,
}

/// A file, or something outside of the code.
#[derive(Debug, sqlx::FromRow, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts", rename = "MapPlace"))]
pub struct PlaceView {
    pub id: i64,
    /// Its path, or `outside:key`.
    pub key: String,
    pub name: String,
    pub title: String,
    pub summary: String,
    pub region: i64,
    pub outside: bool,
    /// The language, or what kind of thing it is if it is outside.
    pub language: String,
    pub lines: i64,
    pub test: bool,
    pub entry: bool,
    pub state: State,
    pub x: f64,
    pub y: f64,
    pub r: f64,
}

/// Id, id of the place or class it is in, name, kind, line, lines, whether
/// others can use it, summary, and where it is from the middle of its file.
#[derive(Debug, sqlx::FromRow, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts", rename = "MapName"))]
pub struct NameRow(
    pub i64,
    pub i64,
    pub String,
    pub String,
    pub i64,
    pub i64,
    pub bool,
    pub String,
    pub f64,
    pub f64,
    pub f64,
);

/// From, to, kind, why, and whether an AI added it.
#[derive(Debug, sqlx::FromRow, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts", rename = "MapLink"))]
pub struct LinkRow(pub i64, pub i64, pub String, pub String, pub bool);

pub async fn view(app: &App, project: &Project) -> Result<MapView> {
    // One transaction, so that no link leads to what is not there yet.
    let mut tx = app.db.read.begin().await?;
    let regions = sqlx::query_as(
        "SELECT id, key, name, summary, origin, tone, x, y, r FROM regions WHERE project_id = ?1
            AND EXISTS (SELECT 1 FROM nodes WHERE region_id = regions.id) ORDER BY id",
    )
    .bind(project.id)
    .fetch_all(&mut *tx)
    .await?;
    let places = sqlx::query_as(
        "SELECT id, key, name, title, summary, region_id AS region, kind = 'outside' AS outside, language,
                lines, is_test AS test, is_entry AS entry,
                CASE WHEN described_at IS NULL THEN 'unknown'
                     WHEN described_hash = hash THEN 'described' ELSE 'changed' END AS state,
                x, y, r
           FROM nodes WHERE project_id = ?1 AND region_id IS NOT NULL ORDER BY id",
    )
    .bind(project.id)
    .fetch_all(&mut *tx)
    .await?;
    let names = sqlx::query_as(
        "SELECT id, parent_id, name, kind, line, lines, is_public, summary, x, y, r
           FROM nodes WHERE project_id = ?1 AND parent_id IS NOT NULL ORDER BY key",
    )
    .bind(project.id)
    .fetch_all(&mut *tx)
    .await?;
    let links = sqlx::query_as(
        "SELECT from_id, to_id, kind, label, origin = 'ai' FROM links WHERE project_id = ?1 ORDER BY id",
    )
    .bind(project.id)
    .fetch_all(&mut *tx)
    .await?;
    Ok(MapView { regions, places, names, links })
}
