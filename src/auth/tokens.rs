use axum::{
    extract::{FromRef, FromRequestParts},
    http::{HeaderMap, header, request::Parts},
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use super::{Access, Agent, Caller, Person, Role, TokenUse, digest, random_secret};
use crate::{
    clock::{MINUTE, now_ms},
    db::Db,
    error::{Error, Result},
    state::AppState,
};

/// Makes a leaked token easy to recognise and to search for.
const PREFIX: &str = "avx_";

#[derive(Debug, FromRow, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase")]
pub struct Token {
    pub id: i64,
    pub name: String,
    pub access: Access,
    pub sensitive: bool,
    pub created_at: i64,
    pub last_used_at: Option<i64>,
    /// The program that used it last, as it introduced itself.
    pub client: String,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(deny_unknown_fields)]
pub struct TokenRequest {
    pub name: String,
    pub access: Access,
    /// Whether it may read pages marked as sensitive.
    pub sensitive: bool,
}

#[derive(Clone)]
pub struct Tokens {
    db: Db,
}

impl Tokens {
    pub fn new(db: Db) -> Self {
        Self { db }
    }

    /// Creates a token. The secret is returned once and never stored.
    pub async fn create(&self, person: &Person, request: &TokenRequest) -> Result<(Token, String)> {
        let name = request.name.trim();
        if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
            return Err(Error::bad_request(
                "invalid_name",
                "give the token a name of up to 60 characters",
            ));
        }
        let secret = format!("{PREFIX}{}", random_secret());
        let created_at = now_ms();
        let mut tx = self.db.write().await?;
        let id = sqlx::query(
            "INSERT INTO tokens(user_id, workspace_id, name, access, sensitive, token_hash, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )
        .bind(person.user_id)
        .bind(person.workspace_id)
        .bind(name)
        .bind(request.access)
        .bind(request.sensitive)
        .bind(&digest(&secret)[..])
        .bind(created_at)
        .execute(&mut *tx)
        .await?
        .last_insert_rowid();
        tx.commit().await?;
        let token = Token {
            id,
            name: name.to_owned(),
            access: request.access,
            sensitive: request.sensitive,
            created_at,
            last_used_at: None,
            client: String::new(),
        };
        Ok((token, secret))
    }

    /// The person's own tokens in this workspace.
    pub async fn list(&self, person: &Person) -> Result<Vec<Token>> {
        Ok(sqlx::query_as(
            "SELECT id, name, access, sensitive, created_at, last_used_at, client FROM tokens
              WHERE user_id = ?1 AND workspace_id = ?2 ORDER BY created_at DESC, id DESC",
        )
        .bind(person.user_id)
        .bind(person.workspace_id)
        .fetch_all(&self.db.read)
        .await?)
    }

    pub async fn revoke(&self, person: &Person, id: i64) -> Result<()> {
        let mut tx = self.db.write().await?;
        sqlx::query("DELETE FROM tokens WHERE id = ?1 AND user_id = ?2")
            .bind(id)
            .bind(person.user_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Looked up by hash, so response timing reveals nothing about the secret.
    /// The answer also says whether this is the first time the token is used.
    pub async fn authenticate(&self, headers: &HeaderMap) -> Result<Option<(Agent, bool)>> {
        let Some(secret) = bearer(headers) else { return Ok(None) };
        type Row = (i64, i64, String, i64, Role, String, Access, bool, Option<i64>);
        let row: Option<Row> = sqlx::query_as(
            "SELECT t.id, t.user_id, u.username, t.workspace_id, m.role, t.name, t.access, t.sensitive,
                    t.last_used_at
               FROM tokens t
               JOIN users u ON u.id = t.user_id
               JOIN members m ON m.user_id = t.user_id AND m.workspace_id = t.workspace_id
              WHERE t.token_hash = ?1",
        )
        .bind(&digest(secret)[..])
        .fetch_optional(&self.db.read)
        .await?;
        let Some((id, user_id, username, workspace_id, role, name, access, sensitive, last_used_at)) =
            row
        else {
            return Ok(None);
        };
        let now = now_ms();
        if last_used_at.is_none_or(|used| now - used > MINUTE) {
            let mut tx = self.db.write().await?;
            sqlx::query("UPDATE tokens SET last_used_at = ?1 WHERE id = ?2")
                .bind(now)
                .bind(id)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
        }
        let token = Some(TokenUse { id, name, access, sensitive });
        let caller = Caller { user_id, username, workspace_id, role, token };
        Ok(Some((Agent(caller), last_used_at.is_none())))
    }

    /// Remembers which program uses a token. Answers whether that is news.
    pub async fn introduce(&self, caller: &Caller, client: &str) -> Result<bool> {
        let Some(token) = &caller.token else { return Ok(false) };
        let client: String = client.chars().filter(|letter| !letter.is_control()).take(80).collect();
        let known: Option<String> = sqlx::query_scalar("SELECT client FROM tokens WHERE id = ?1")
            .bind(token.id)
            .fetch_optional(&self.db.read)
            .await?;
        if client.is_empty() || known.as_deref() == Some(client.as_str()) {
            return Ok(false);
        }
        let mut tx = self.db.write().await?;
        sqlx::query("UPDATE tokens SET client = ?1 WHERE id = ?2")
            .bind(client)
            .bind(token.id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(true)
    }
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    // The scheme name is case-insensitive (RFC 9110).
    let (scheme, secret) = headers.get(header::AUTHORIZATION)?.to_str().ok()?.split_once(' ')?;
    let secret = secret.trim();
    (scheme.eq_ignore_ascii_case("bearer") && secret.starts_with(PREFIX) && secret.len() <= 128)
        .then_some(secret)
}

impl<S> FromRequestParts<S> for Agent
where
    S: Send + Sync,
    AppState: FromRef<S>,
{
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self> {
        let app = AppState::from_ref(state);
        let (agent, first) =
            app.tokens.authenticate(&parts.headers).await?.ok_or(Error::Unauthorized)?;
        if first {
            // The page that shows how to connect is waiting for this.
            app.events.send(&agent, crate::events::Topic::Tokens, None);
        }
        Ok(agent)
    }
}
