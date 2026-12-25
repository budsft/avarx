//! How the app looks for one person.

use serde::{Deserialize, Serialize};

use crate::{auth::Person, clock::now_ms, error::Result, state::App, words::words};

words! {
    Theme {
        Default = "default",
        Atlas = "atlas",
        Cyberpunk = "cyberpunk",
    }

    /// Light or dark, for the theme that has both.
    Mode { System = "system", Light = "light", Dark = "dark" }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub mode: Mode,
    /// Rain, drifting fog and traffic on the map.
    pub ambience: bool,
}

impl Default for Look {
    fn default() -> Self {
        Self { theme: Theme::Default, mode: Mode::System, ambience: true }
    }
}

pub async fn load(app: &App, user_id: i64) -> Result<Look> {
    let stored: String = sqlx::query_scalar("SELECT look FROM users WHERE id = ?1")
        .bind(user_id)
        .fetch_one(&app.db.read)
        .await?;
    // A look from a newer version is not worth an error.
    Ok(serde_json::from_str(&stored).unwrap_or_default())
}

pub async fn save(app: &App, person: &Person, look: Look) -> Result<()> {
    let mut tx = app.db.write().await?;
    sqlx::query("UPDATE users SET look = ?1, updated_at = ?2 WHERE id = ?3")
        .bind(serde_json::to_string(&look)?)
        .bind(now_ms())
        .bind(person.user_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}
