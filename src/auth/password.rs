use std::sync::Arc;

use argon2::{Argon2, PasswordHasher as _, PasswordVerifier as _, password_hash::phc::PasswordHash};
use tokio::sync::Semaphore;

use crate::error::{Error, Result};

pub const MIN_PASSWORD: usize = 10;
const MAX_PASSWORD: usize = 256;

/// Argon2id with the recommended defaults. Each hash takes about 20 MiB and a
/// noticeable moment of CPU, so only two run at once.
pub struct PasswordHasher {
    slots: Arc<Semaphore>,
}

impl Default for PasswordHasher {
    fn default() -> Self {
        Self { slots: Arc::new(Semaphore::new(2)) }
    }
}

impl PasswordHasher {
    pub async fn hash(&self, password: &str) -> Result<String> {
        let length = password.chars().count();
        if !(MIN_PASSWORD..=MAX_PASSWORD).contains(&length) {
            return Err(Error::bad_request(
                "weak_password",
                format!("choose a password of at least {MIN_PASSWORD} characters"),
            ));
        }
        let password = password.to_owned();
        self.run(move || {
            let hash: PasswordHash = Argon2::default()
                .hash_password(password.as_bytes())
                .map_err(|error| Error::internal("could not hash a password", error))?;
            Ok(hash.to_string())
        })
        .await
    }

    /// Without a stored hash this does the same work and answers `false`.
    pub async fn verify(&self, password: &str, stored: Option<&str>) -> Result<bool> {
        if password.len() > MAX_PASSWORD * 4 {
            return Ok(false);
        }
        let password = password.to_owned();
        let stored = stored.map(ToOwned::to_owned);
        self.run(move || {
            let argon = Argon2::default();
            match stored {
                Some(stored) => {
                    let hash = PasswordHash::new(&stored)
                        .map_err(|error| Error::internal("a stored password hash is invalid", error))?;
                    Ok(argon.verify_password(password.as_bytes(), &hash).is_ok())
                }
                None => {
                    let _: Result<PasswordHash, _> = argon.hash_password(password.as_bytes());
                    Ok(false)
                }
            }
        })
        .await
    }

    async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let _slot = self.slots.acquire().await.map_err(|_| Error::Internal)?;
        tokio::task::spawn_blocking(work)
            .await
            .map_err(|error| Error::internal("password task failed", error))?
    }
}
