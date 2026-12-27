//! The map of a project: what a scan found, and what an AI said about it.
//!
//! A map has regions, places in them (files, and things outside of the code),
//! and the names inside of files. A scan replaces what it found before and
//! never touches a description.

mod describe;
mod folders;
mod layout;
mod pack;
mod place;
mod stand_out;
mod take;
mod tell;
mod tickets;
mod view;

pub use describe::{Described, Description, describe, edit_place, edit_region};
pub(crate) use folders::group;
pub(crate) use stand_out::{circles, shortest_round};
pub use take::{Taken, take};
pub use tell::{about, overview, progress, search, work};
pub use tickets::Tickets;
pub use view::{MapView, view};

use sqlx::{FromRow, Sqlite, Transaction};

use crate::{error::Result, words::words};

/// Regions keep one of so many colours. The web app has a palette for each
/// theme with this many entries.
const TONES: i64 = 12;

words! {
    /// Where a region, or a link, comes from.
    Origin { Folder = "folder", Scan = "scan", Ai = "ai", Person = "person" }

    /// How much is known about a file.
    State {
        /// Nobody has said yet what it is for.
        Unknown = "unknown",
        Described = "described",
        /// It is not the same any more as when it was described.
        Changed = "changed",
    }
}

type Tx = Transaction<'static, Sqlite>;

#[derive(Debug, Clone, FromRow)]
struct Region {
    id: i64,
    key: String,
    name: String,
    origin: Origin,
    tone: i64,
}

async fn regions(tx: &mut Tx, project_id: i64) -> Result<Vec<Region>> {
    Ok(sqlx::query_as(
        "SELECT id, key, name, origin, tone FROM regions WHERE project_id = ?1 ORDER BY id",
    )
    .bind(project_id)
    .fetch_all(&mut **tx)
    .await?)
}

/// Adds a region in the colour that is used least.
async fn add_region(
    tx: &mut Tx,
    project_id: i64,
    known: &mut Vec<Region>,
    key: &str,
    name: &str,
    summary: &str,
    origin: Origin,
) -> Result<i64> {
    let used = |tone: i64| known.iter().filter(|region| region.tone == tone).count();
    let tone = (0..TONES).min_by_key(|tone| used(*tone)).unwrap_or_default();
    let id = sqlx::query(
        "INSERT INTO regions(project_id, key, name, summary, origin, tone) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )
    .bind(project_id)
    .bind(key)
    .bind(name)
    .bind(summary)
    .bind(origin)
    .bind(tone)
    .execute(&mut **tx)
    .await?
    .last_insert_rowid();
    known.push(Region { id, key: key.to_owned(), name: name.to_owned(), origin, tone });
    Ok(id)
}

/// A folder without files is gone. A region that an AI has named may get its
/// files with the next part of the work, so it stays until all are described.
async fn remove_empty_regions(tx: &mut Tx, project_id: i64) -> Result<()> {
    sqlx::query(
        "DELETE FROM regions WHERE project_id = ?1
            AND NOT EXISTS (SELECT 1 FROM nodes WHERE region_id = regions.id)
            AND (origin = 'folder'
                 OR NOT EXISTS (SELECT 1 FROM nodes WHERE project_id = ?1 AND kind = 'file'
                                   AND described_at IS NULL))",
    )
    .bind(project_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
