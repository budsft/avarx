//! Who is in a workspace. Every change goes through here, because each one has
//! to leave an owner, and nothing that would let somebody back in.

use sqlx::{Sqlite, Transaction};

use super::Role;
use crate::{
    clock::now_ms,
    error::{Error, Result},
};

type Tx = Transaction<'static, Sqlite>;

/// Takes somebody into a workspace, or gives them another role there.
pub(crate) async fn give_role(tx: &mut Tx, workspace_id: i64, user_id: i64, role: Role) -> Result<()> {
    sqlx::query(
        "INSERT INTO members(workspace_id, user_id, role, created_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(workspace_id, user_id) DO UPDATE SET role = excluded.role",
    )
    .bind(workspace_id)
    .bind(user_id)
    .bind(role)
    .bind(now_ms())
    .execute(&mut **tx)
    .await?;
    if role < Role::Owner {
        forget_invitations_by(tx, workspace_id, user_id).await?;
    }
    must_have_an_owner(tx, workspace_id).await
}

/// Takes somebody out of a workspace, with all they could come back with. Their
/// account stays, and so does their name on what they wrote.
pub(crate) async fn remove(tx: &mut Tx, workspace_id: i64, user_id: i64) -> Result<()> {
    let removed = sqlx::query("DELETE FROM members WHERE workspace_id = ?1 AND user_id = ?2")
        .bind(workspace_id)
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    if removed.rows_affected() == 0 {
        return Err(unknown_person());
    }
    // A new invitation would otherwise bring these back to life.
    for secrets in [
        "DELETE FROM sessions WHERE workspace_id = ?1 AND user_id = ?2",
        "DELETE FROM tokens WHERE workspace_id = ?1 AND user_id = ?2",
    ] {
        sqlx::query(secrets).bind(workspace_id).bind(user_id).execute(&mut **tx).await?;
    }
    forget_invitations_by(tx, workspace_id, user_id).await?;
    must_have_an_owner(tx, workspace_id).await
}

pub(crate) fn unknown_person() -> Error {
    Error::not_found("unknown_person", "this person is not in the workspace")
}

/// Whoever made a link knows it, and could use it to become an owner again.
async fn forget_invitations_by(tx: &mut Tx, workspace_id: i64, user_id: i64) -> Result<()> {
    sqlx::query("DELETE FROM invitations WHERE workspace_id = ?1 AND created_by = ?2")
        .bind(workspace_id)
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

async fn must_have_an_owner(tx: &mut Tx, workspace_id: i64) -> Result<()> {
    let has_one: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM members WHERE workspace_id = ?1 AND role = 'owner')",
    )
    .bind(workspace_id)
    .fetch_one(&mut **tx)
    .await?;
    if has_one {
        Ok(())
    } else {
        Err(Error::conflict("last_owner", "a workspace needs at least one owner"))
    }
}
