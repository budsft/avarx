use axum::http::{HeaderMap, HeaderValue, header};
use serde::Serialize;
use tokio::sync::watch;

use super::{Caller, Person, Role, digest, random_secret};
use crate::{
    clock::{DAY, MINUTE, now_ms},
    db::Db,
    error::{Error, Result},
};

const COOKIE: &str = "avarx_session";
/// A session ends 30 days after it was last used.
const LIFETIME: i64 = 30 * DAY;
const TOUCH_INTERVAL: i64 = 5 * MINUTE;

/// A signed-in device, as listed in Settings.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: i64,
    pub user_agent: String,
    pub created_at: i64,
    pub last_seen_at: i64,
    pub current: bool,
}

pub struct Sessions {
    db: Db,
    /// Says that some have ended, for what an open page still listens to.
    ended: watch::Sender<()>,
}

impl Sessions {
    pub fn new(db: Db) -> Self {
        Self { db, ended: watch::Sender::new(()) }
    }

    /// Starts a session in the person's oldest workspace and returns the
    /// `Set-Cookie` value.
    pub async fn start(&self, user_id: i64, headers: &HeaderMap) -> Result<HeaderValue> {
        let token = random_secret();
        let now = now_ms();
        let user_agent: String = headers
            .get(header::USER_AGENT)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .chars()
            .take(300)
            .collect();
        let mut tx = self.db.write().await?;
        let started = sqlx::query(
            "INSERT INTO sessions(user_id, workspace_id, token_hash, user_agent, created_at, last_seen_at,
                                  expires_at)
             SELECT ?1, workspace_id, ?2, ?3, ?4, ?4, ?5 FROM members WHERE user_id = ?1
              ORDER BY created_at, workspace_id LIMIT 1",
        )
        .bind(user_id)
        .bind(&digest(&token)[..])
        .bind(user_agent)
        .bind(now)
        .bind(now + LIFETIME)
        .execute(&mut *tx)
        .await?;
        if started.rows_affected() == 0 {
            return Err(Error::Forbidden(
                "this account is not in a workspace; ask an owner of one for an invitation",
            ));
        }
        tx.commit().await?;
        Ok(cookie(&token, LIFETIME / 1000, is_https(headers)))
    }

    pub async fn authenticate(&self, headers: &HeaderMap) -> Result<Option<Person>> {
        let Some(token) = session_token(headers) else { return Ok(None) };
        let now = now_ms();
        // Somebody who left the workspace has no role in it, and no session.
        let row: Option<(i64, i64, String, i64, Role, i64)> = sqlx::query_as(
            "SELECT s.id, s.user_id, u.username, s.workspace_id, m.role, s.last_seen_at
               FROM sessions s
               JOIN users u ON u.id = s.user_id
               JOIN members m ON m.user_id = s.user_id AND m.workspace_id = s.workspace_id
              WHERE s.token_hash = ?1 AND s.expires_at > ?2",
        )
        .bind(&digest(token)[..])
        .bind(now)
        .fetch_optional(&self.db.read)
        .await?;
        let Some((session_id, user_id, username, workspace_id, role, last_seen_at)) = row else {
            return Ok(None);
        };
        if now - last_seen_at > TOUCH_INTERVAL {
            let mut tx = self.db.write().await?;
            sqlx::query("UPDATE sessions SET last_seen_at = ?1, expires_at = ?2 WHERE id = ?3")
                .bind(now)
                .bind(now + LIFETIME)
                .bind(session_id)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
        }
        let caller = Caller { user_id, username, workspace_id, role, token: None };
        Ok(Some(Person { caller, session_id }))
    }

    pub async fn list(&self, person: &Person) -> Result<Vec<Device>> {
        let rows: Vec<(i64, String, i64, i64)> = sqlx::query_as(
            "SELECT id, user_agent, created_at, last_seen_at FROM sessions
              WHERE user_id = ?1 AND expires_at > ?2 ORDER BY last_seen_at DESC",
        )
        .bind(person.user_id)
        .bind(now_ms())
        .fetch_all(&self.db.read)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, user_agent, created_at, last_seen_at)| Device {
                id,
                user_agent,
                created_at,
                last_seen_at,
                current: id == person.session_id,
            })
            .collect())
    }

    pub async fn end(&self, person: &Person, session_id: i64) -> Result<()> {
        let mut tx = self.db.write().await?;
        sqlx::query("DELETE FROM sessions WHERE id = ?1 AND user_id = ?2")
            .bind(session_id)
            .bind(person.user_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        self.some_ended();
        Ok(())
    }

    pub async fn end_others(&self, person: &Person) -> Result<()> {
        let mut tx = self.db.write().await?;
        sqlx::query("DELETE FROM sessions WHERE user_id = ?1 AND id <> ?2")
            .bind(person.user_id)
            .bind(person.session_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        self.some_ended();
        Ok(())
    }

    /// To be called after sessions were deleted.
    pub fn some_ended(&self) {
        self.ended.send_replace(());
    }

    /// Waits until this session is gone, whoever ended it.
    pub async fn until_ended(&self, person: &Person) {
        let mut news = self.ended.subscribe();
        // Asked before the first news, because it may have ended just now.
        while self.exists(person).await {
            if news.changed().await.is_err() {
                return;
            }
        }
    }

    async fn exists(&self, person: &Person) -> bool {
        // SQLite gives the number of a deleted session to a new one.
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM sessions WHERE id = ?1 AND user_id = ?2 AND workspace_id = ?3)",
        )
        .bind(person.session_id)
        .bind(person.user_id)
        .bind(person.workspace_id)
        .fetch_one(&self.db.read)
        .await
        .unwrap_or(false)
    }
}

/// `Secure` only when the browser reached us over HTTPS: a home network
/// without TLS would otherwise never get its cookie back.
pub(crate) fn is_https(headers: &HeaderMap) -> bool {
    headers.get("x-forwarded-proto").is_some_and(|value| value.as_bytes() == b"https")
}

fn cookie(token: &str, max_age: i64, secure: bool) -> HeaderValue {
    let secure = if secure { "; Secure" } else { "" };
    HeaderValue::try_from(format!(
        "{COOKIE}={token}; Path=/; Max-Age={max_age}; HttpOnly; SameSite=Lax{secure}"
    ))
    .expect("the token is hexadecimal")
}

pub fn clear_cookie(headers: &HeaderMap) -> HeaderValue {
    cookie("", 0, is_https(headers))
}

fn session_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == COOKIE)
        .map(|(_, token)| token)
        .filter(|token| token.len() == 64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cookies_are_parsed_and_marked_secure_behind_https() {
        let token = "a".repeat(64);
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_str(&format!("theme=dark; {COOKIE}={token}")).unwrap(),
        );
        assert_eq!(session_token(&headers), Some(token.as_str()));
        assert!(!cookie(&token, 1, is_https(&headers)).to_str().unwrap().contains("Secure"));
        headers.insert("x-forwarded-proto", HeaderValue::from_static("https"));
        assert!(cookie(&token, 1, is_https(&headers)).to_str().unwrap().ends_with("; Secure"));
        headers.insert(header::COOKIE, HeaderValue::from_static("avarx_session=short"));
        assert_eq!(session_token(&headers), None);
    }
}
