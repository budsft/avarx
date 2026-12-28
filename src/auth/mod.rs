//! People sign in with a password, AIs with a token. Both act in one
//! workspace, with the role the person has there. Secrets are stored only as
//! hashes.

mod caller;
pub(crate) mod members;
mod password;
mod sessions;
mod throttle;
mod tokens;

use std::sync::Mutex;

use rand::{RngExt, distr::slice::Choose};
use sha2::{Digest, Sha256};
use sqlx::{Sqlite, Transaction};
use subtle::ConstantTimeEq;

pub use caller::{Access, Agent, Caller, Person, Role, TokenUse};
pub use password::{MIN_PASSWORD, PasswordHasher};
pub(crate) use sessions::is_https;
pub use sessions::{Device, Sessions, clear_cookie};
pub use throttle::{ClientKey, Throttle};
pub use tokens::{Token, TokenRequest, Tokens};

use crate::{
    clock::now_ms,
    db::Db,
    error::{Error, Result},
};

pub(crate) fn digest(secret: &str) -> [u8; 32] {
    Sha256::digest(secret.as_bytes()).into()
}

/// 256 bits of randomness as text.
pub(crate) fn random_secret() -> String {
    hex::encode(rand::rng().random::<[u8; 32]>())
}

/// Accounts and the code that protects the very first sign-up.
pub struct Accounts {
    db: Db,
    setup_code: Mutex<Option<String>>,
    passwords: PasswordHasher,
}

impl Accounts {
    pub fn new(db: Db, setup_code: Option<String>) -> Self {
        let code = setup_code.unwrap_or_else(random_setup_code);
        Self { db, setup_code: Mutex::new(Some(code)), passwords: PasswordHasher::default() }
    }

    pub async fn needs_setup(&self) -> Result<bool> {
        let users: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM users").fetch_one(&self.db.read).await?;
        Ok(users == 0)
    }

    /// The code to show in the log while no account exists.
    pub fn setup_code(&self) -> Option<String> {
        self.setup_code.lock().ok()?.clone()
    }

    /// Creates the first account, and the workspace it owns.
    pub async fn set_up(&self, code: &str, username: &str, password: &str) -> Result<i64> {
        let expected = self.setup_code().ok_or_else(setup_closed)?;
        if !bool::from(expected.as_bytes().ct_eq(code.trim().to_ascii_uppercase().as_bytes())) {
            return Err(Error::Forbidden("that setup code is not right"));
        }
        let account = self.prepare(username, password).await?;
        let mut tx = self.db.write().await?;
        // Re-checked inside the write lock, so two setups cannot both win.
        let is_first: bool =
            sqlx::query_scalar("SELECT NOT EXISTS (SELECT 1 FROM users)").fetch_one(&mut *tx).await?;
        if !is_first {
            return Err(setup_closed());
        }
        let user_id = account.create(&mut tx).await?;
        let workspace_id = sqlx::query("INSERT INTO workspaces(name, created_at) VALUES (?1, ?2)")
            .bind(account.username)
            .bind(now_ms())
            .execute(&mut *tx)
            .await?
            .last_insert_rowid();
        members::give_role(&mut tx, workspace_id, user_id, Role::Owner).await?;
        tx.commit().await?;
        if let Ok(mut code) = self.setup_code.lock() {
            *code = None;
        }
        Ok(user_id)
    }

    /// Checks name and password, and does the slow part of a new account before
    /// anything is locked.
    pub(crate) async fn prepare<'a>(&self, username: &'a str, password: &str) -> Result<NewAccount<'a>> {
        let username = valid_username(username)?;
        Ok(NewAccount { username, hash: self.passwords.hash(password).await? })
    }

    /// Creates an account in the first workspace, or gives an existing one
    /// another role and password. For the command line.
    pub async fn add_person(&self, username: &str, password: &str, role: Role) -> Result<()> {
        let NewAccount { username, hash } = self.prepare(username, password).await?;
        let mut tx = self.db.write().await?;
        let workspace_id: i64 = sqlx::query_scalar("SELECT id FROM workspaces ORDER BY id LIMIT 1")
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| Error::not_found("no_account", "set up the first account in the browser"))?;
        let user_id: i64 = sqlx::query_scalar(
            "INSERT INTO users(username, password_hash, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)
             ON CONFLICT(username) DO UPDATE SET password_hash = excluded.password_hash,
                                                 updated_at = excluded.updated_at
             RETURNING id",
        )
        .bind(username)
        .bind(hash)
        .bind(now_ms())
        .fetch_one(&mut *tx)
        .await?;
        members::give_role(&mut tx, workspace_id, user_id, role).await?;
        tx.commit().await?;
        Ok(())
    }

    /// The user's id when the credentials match.
    pub async fn verify(&self, username: &str, password: &str) -> Result<Option<i64>> {
        let user: Option<(i64, String)> =
            sqlx::query_as("SELECT id, password_hash FROM users WHERE username = ?1")
                .bind(username.trim())
                .fetch_optional(&self.db.read)
                .await?;
        // An unknown name is still hashed, so it takes as long as a wrong password.
        let hash = user.as_ref().map(|(_, hash)| hash.as_str());
        let matches = self.passwords.verify(password, hash).await?;
        Ok(user.filter(|_| matches).map(|(id, _)| id))
    }

    pub async fn change_password(&self, user_id: i64, current: &str, new: &str) -> Result<()> {
        let hash: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = ?1")
            .bind(user_id)
            .fetch_one(&self.db.read)
            .await?;
        if !self.passwords.verify(current, Some(&hash)).await? {
            return Err(Error::bad_request("wrong_password", "your current password is not right"));
        }
        self.set_password(user_id, new).await
    }

    async fn set_password(&self, user_id: i64, password: &str) -> Result<()> {
        let hash = self.passwords.hash(password).await?;
        let mut tx = self.db.write().await?;
        sqlx::query("UPDATE users SET password_hash = ?1, updated_at = ?2 WHERE id = ?3")
            .bind(hash)
            .bind(now_ms())
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Recovery from the command line: a new password and no signed-in devices.
    /// Without a name it is about the first account.
    pub async fn reset(&self, username: Option<&str>, password: &str) -> Result<String> {
        let (id, username): (i64, String) = sqlx::query_as(
            "SELECT id, username FROM users WHERE ?1 IS NULL OR username = ?1 ORDER BY id LIMIT 1",
        )
        .bind(username)
        .fetch_optional(&self.db.read)
        .await?
        .ok_or_else(|| Error::not_found("no_account", "there is no such account"))?;
        self.set_password(id, password).await?;
        let mut tx = self.db.write().await?;
        sqlx::query("DELETE FROM sessions WHERE user_id = ?1").bind(id).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(username)
    }
}

/// An account that is ready to be created.
pub(crate) struct NewAccount<'a> {
    username: &'a str,
    hash: String,
}

impl NewAccount<'_> {
    /// Refused if somebody has the name already.
    pub(crate) async fn create(&self, tx: &mut Transaction<'static, Sqlite>) -> Result<i64> {
        let created = sqlx::query(
            "INSERT INTO users(username, password_hash, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)
             ON CONFLICT(username) DO NOTHING",
        )
        .bind(self.username)
        .bind(&self.hash)
        .bind(now_ms())
        .execute(&mut **tx)
        .await?;
        if created.rows_affected() == 0 {
            return Err(Error::conflict(
                "name_taken",
                "that name is taken; choose another one, or enter its password if it is yours",
            ));
        }
        Ok(created.last_insert_rowid())
    }
}

fn setup_closed() -> Error {
    Error::conflict("already_set_up", "this Avarx is already set up; sign in instead")
}

fn valid_username(value: &str) -> Result<&str> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > 64 || value.chars().any(char::is_control) {
        return Err(Error::bad_request("invalid_username", "choose a name of 1 to 64 characters"));
    }
    Ok(value)
}

/// Two groups of four, without characters that are easy to misread.
fn random_setup_code() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let letters = Choose::new(ALPHABET).expect("the alphabet is not empty");
    let code: String = rand::rng().sample_iter(letters).take(8).map(|byte| *byte as char).collect();
    format!("{}-{}", &code[..4], &code[4..])
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn accounts() -> (tempfile::TempDir, Accounts) {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(&dir.path().join("test.db")).await.unwrap();
        (dir, Accounts::new(db, Some("ABCD-2345".into())))
    }

    #[tokio::test]
    async fn the_first_account_needs_the_code_and_closes_setup() {
        let (_dir, accounts) = accounts().await;
        assert!(accounts.needs_setup().await.unwrap());
        assert!(matches!(
            accounts.set_up("WRONG", "vera", "correct horse").await,
            Err(Error::Forbidden(_))
        ));
        accounts.set_up(" abcd-2345 ", " vera ", "correct horse").await.unwrap();
        assert!(!accounts.needs_setup().await.unwrap());
        assert!(accounts.setup_code().is_none());
        assert!(matches!(
            accounts.set_up("ABCD-2345", "eve", "correct horse").await,
            Err(Error::Conflict { .. })
        ));
    }

    #[tokio::test]
    async fn credentials_are_checked_and_can_change() {
        let (_dir, accounts) = accounts().await;
        let id = accounts.set_up("ABCD-2345", "vera", "correct horse").await.unwrap();
        assert_eq!(accounts.verify("VERA", "correct horse").await.unwrap(), Some(id));
        assert_eq!(accounts.verify("vera", "wrong horse!").await.unwrap(), None);
        assert_eq!(accounts.verify("eve", "correct horse").await.unwrap(), None);
        assert!(accounts.change_password(id, "wrong horse!", "battery staple").await.is_err());
        accounts.change_password(id, "correct horse", "battery staple").await.unwrap();
        assert_eq!(accounts.verify("vera", "battery staple").await.unwrap(), Some(id));
        assert_eq!(accounts.reset(None, "another secret").await.unwrap(), "vera");
        assert_eq!(accounts.verify("vera", "another secret").await.unwrap(), Some(id));
        assert!(accounts.reset(Some("eve"), "another secret").await.is_err());
    }

    #[tokio::test]
    async fn a_workspace_keeps_an_owner() {
        let (_dir, accounts) = accounts().await;
        assert!(accounts.add_person("mona", "correct horse", Role::Editor).await.is_err());
        accounts.set_up("ABCD-2345", "vera", "correct horse").await.unwrap();
        accounts.add_person("mona", "correct horse", Role::Editor).await.unwrap();
        assert!(accounts.verify("mona", "correct horse").await.unwrap().is_some());
        assert!(matches!(
            accounts.add_person("vera", "correct horse", Role::Viewer).await,
            Err(Error::Conflict { .. })
        ));
        accounts.add_person("mona", "correct horse", Role::Owner).await.unwrap();
        accounts.add_person("vera", "correct horse", Role::Viewer).await.unwrap();
    }

    #[test]
    fn setup_codes_are_readable() {
        let code = random_setup_code();
        assert_eq!(code.len(), 9);
        assert!(!code.contains(['0', 'O', '1', 'I']));
        assert_ne!(code, random_setup_code());
    }
}
