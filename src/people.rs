//! The people of a workspace, and the links that let new ones in.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::{
    activity::{self, Action},
    auth::{Caller, NewAccount, Role, digest, members, random_secret},
    clock::{DAY, now_ms},
    error::{Error, Result},
    events::Topic,
    state::App,
};

/// How long a link can be used.
const LIFETIME: i64 = 7 * DAY;

#[derive(Debug, FromRow, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub id: i64,
    pub username: String,
    pub role: Role,
    pub joined_at: i64,
}

#[derive(Debug, FromRow, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase")]
pub struct Invitation {
    pub id: i64,
    pub role: Role,
    /// Whom it is for, in the words of who made it.
    pub note: String,
    pub invited_by: String,
    pub expires_at: i64,
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct People {
    pub members: Vec<Member>,
    /// Those that can still be used.
    pub invitations: Vec<Invitation>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(deny_unknown_fields)]
pub struct InvitationRequest {
    pub role: Role,
    pub note: String,
}

/// What somebody with a link is told before they accept it.
#[derive(Debug, FromRow, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub workspace: String,
    pub role: Role,
    pub invited_by: String,
    pub expires_at: i64,
}

pub async fn list(app: &App, caller: &Caller) -> Result<People> {
    let members = sqlx::query_as(
        "SELECT u.id, u.username, m.role, m.created_at AS joined_at
           FROM members m JOIN users u ON u.id = m.user_id
          WHERE m.workspace_id = ?1 ORDER BY m.created_at, u.id",
    )
    .bind(caller.workspace_id)
    .fetch_all(&app.db.read)
    .await?;
    let invitations = sqlx::query_as(
        "SELECT i.id, i.role, i.note, u.username AS invited_by, i.expires_at
           FROM invitations i JOIN users u ON u.id = i.created_by
          WHERE i.workspace_id = ?1 AND i.expires_at > ?2 ORDER BY i.id DESC",
    )
    .bind(caller.workspace_id)
    .bind(now_ms())
    .fetch_all(&app.db.read)
    .await?;
    Ok(People { members, invitations })
}

/// An invitation that was just made.
pub struct Invited {
    pub id: i64,
    pub expires_at: i64,
    /// Returned once and never stored.
    pub secret: String,
}

pub async fn invite(app: &App, caller: &Caller, request: &InvitationRequest) -> Result<Invited> {
    caller.must_own()?;
    let note = request.note.trim();
    if note.chars().count() > 80 || note.chars().any(char::is_control) {
        return Err(Error::bad_request("invalid_note", "keep the note under 80 characters"));
    }
    let secret = random_secret();
    let now = now_ms();
    let expires_at = now + LIFETIME;
    let mut tx = app.db.write().await?;
    sqlx::query("DELETE FROM invitations WHERE expires_at <= ?1").bind(now).execute(&mut *tx).await?;
    let id = sqlx::query(
        "INSERT INTO invitations(workspace_id, role, note, token_hash, created_at, created_by, expires_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )
    .bind(caller.workspace_id)
    .bind(request.role)
    .bind(note)
    .bind(&digest(&secret)[..])
    .bind(now)
    .bind(caller.user_id)
    .bind(expires_at)
    .execute(&mut *tx)
    .await?
    .last_insert_rowid();
    tx.commit().await?;
    app.events.send(caller, Topic::People, None);
    Ok(Invited { id, expires_at, secret })
}

pub async fn take_back(app: &App, caller: &Caller, invitation_id: i64) -> Result<()> {
    caller.must_own()?;
    let mut tx = app.db.write().await?;
    sqlx::query("DELETE FROM invitations WHERE id = ?1 AND workspace_id = ?2")
        .bind(invitation_id)
        .bind(caller.workspace_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    app.events.send(caller, Topic::People, None);
    Ok(())
}

pub async fn change_role(app: &App, caller: &Caller, user_id: i64, role: Role) -> Result<()> {
    caller.must_own()?;
    let mut tx = app.db.write().await?;
    let is_member: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM members WHERE workspace_id = ?1 AND user_id = ?2)",
    )
    .bind(caller.workspace_id)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await?;
    if !is_member {
        return Err(members::unknown_person());
    }
    members::give_role(&mut tx, caller.workspace_id, user_id, role).await?;
    tx.commit().await?;
    app.scans.forget(caller.workspace_id, user_id);
    app.events.send(caller, Topic::People, None);
    Ok(())
}

/// Takes somebody out of the workspace, which can be the caller.
pub async fn remove(app: &App, caller: &Caller, user_id: i64) -> Result<()> {
    caller.must_own()?;
    let mut tx = app.db.write().await?;
    members::remove(&mut tx, caller.workspace_id, user_id).await?;
    tx.commit().await?;
    app.scans.forget(caller.workspace_id, user_id);
    app.sessions.some_ended();
    app.events.send(caller, Topic::People, None);
    Ok(())
}

/// What a link is for. Whoever has it may know.
pub async fn offer(app: &App, secret: &str) -> Result<Offer> {
    sqlx::query_as(
        "SELECT w.name AS workspace, i.role, u.username AS invited_by, i.expires_at
           FROM invitations i
           JOIN workspaces w ON w.id = i.workspace_id
           JOIN users u ON u.id = i.created_by
          WHERE i.token_hash = ?1 AND i.expires_at > ?2",
    )
    .bind(&digest(secret)[..])
    .bind(now_ms())
    .fetch_optional(&app.db.read)
    .await?
    .ok_or_else(no_invitation)
}

enum Account<'a> {
    Known(i64),
    New(NewAccount<'a>),
}

/// Uses up a link: somebody new gets an account, and somebody who has one, such
/// as a person who was here before, comes in with it. If this is refused, the
/// link can still be used.
pub async fn accept(app: &App, secret: &str, username: &str, password: &str) -> Result<Caller> {
    // Hashing a password is work that only a good link is worth.
    offer(app, secret).await?;
    let account = match app.accounts.verify(username, password).await? {
        Some(user_id) => Account::Known(user_id),
        None => Account::New(app.accounts.prepare(username, password).await?),
    };
    let mut tx = app.db.write().await?;
    let (workspace_id, role): (i64, Role) = sqlx::query_as(
        "DELETE FROM invitations WHERE token_hash = ?1 AND expires_at > ?2 RETURNING workspace_id, role",
    )
    .bind(&digest(secret)[..])
    .bind(now_ms())
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(no_invitation)?;
    let user_id = match account {
        Account::Known(user_id) => user_id,
        Account::New(account) => account.create(&mut tx).await?,
    };
    let (username, is_member): (String, bool) = sqlx::query_as(
        "SELECT username, EXISTS (SELECT 1 FROM members WHERE workspace_id = ?1 AND user_id = users.id)
           FROM users WHERE id = ?2",
    )
    .bind(workspace_id)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await?;
    if is_member {
        // The link would only change their role.
        return Err(Error::conflict(
            "already_here",
            "you are in this workspace already; leave the link to the person it is for",
        ));
    }
    members::give_role(&mut tx, workspace_id, user_id, role).await?;
    let caller = Caller { user_id, username, workspace_id, role, token: None };
    activity::note(&mut tx, &caller, None, Action::Joined, role.as_str(), 1).await?;
    tx.commit().await?;
    app.events.send(&caller, Topic::People, None);
    Ok(caller)
}

fn no_invitation() -> Error {
    Error::not_found(
        "no_invitation",
        "this invitation was used, was taken back or is too old; ask for a new one",
    )
}
