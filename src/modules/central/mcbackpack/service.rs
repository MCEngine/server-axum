//! What the MCBackpack plugin may do with backpacks and their passwords.

use axum::extract::FromRef;

use super::repository::{self, BackpackRecord, NewBackpack};
use crate::error::{Error, Result};
use crate::modules::auth::{hash_password, verify_password};
use crate::modules::central::http::AccountKey;
use crate::modules::central::universe::ensure_account;
use crate::state::AppState;

#[derive(Clone)]
pub struct BackpackService(AppState);

impl FromRef<AppState> for BackpackService {
    fn from_ref(app: &AppState) -> Self {
        Self(app.clone())
    }
}

fn no_such_backpack() -> Error {
    Error::not_found("backpack_not_found", "No such backpack.")
}

/// Fails when a change found no backpack.
fn found(rows: u64) -> Result<()> {
    if rows == 0 { Err(no_such_backpack()) } else { Ok(()) }
}

impl BackpackService {
    /// Adds a backpack. One that is already there stays as it is, so a repeated request
    /// never empties it.
    pub async fn create(&self, new: &NewBackpack) -> Result<()> {
        let (tx, at) = (self.0.db.begin().await?, self.0.now());
        if let Some(owner) = &new.owner {
            ensure_account(&tx, owner, at).await?;
        }
        repository::insert_backpack(&tx, new, at).await?;
        Ok(tx.commit().await?)
    }

    pub async fn find(&self, id: &str) -> Result<BackpackRecord> {
        repository::find(&self.0.db, id).await?.ok_or_else(no_such_backpack)
    }

    pub async fn list(&self, owner: &AccountKey, limit: i64) -> Result<Vec<BackpackRecord>> {
        Ok(repository::list(&self.0.db, owner, limit).await?)
    }

    /// Gives a backpack an owner, and answers whether it had none.
    pub async fn claim(&self, id: &str, owner: &AccountKey) -> Result<bool> {
        let (tx, at) = (self.0.db.begin().await?, self.0.now());
        ensure_account(&tx, owner, at).await?;
        if repository::claim(&tx, id, owner, at).await? > 0 {
            tx.commit().await?;
            return Ok(true);
        }
        drop(tx); // Neither an unknown backpack nor a claimed one adds the account.
        self.find(id).await.map(|_| false)
    }

    pub async fn set_password(&self, id: &str, password: &str) -> Result<()> {
        let hash = hash_password(password).await?;
        found(repository::set_password(&self.0.db, id, Some(&hash), self.0.now()).await?)
    }

    /// Whether a password opens a backpack. Every password opens one without a password.
    pub async fn check_password(&self, id: &str, password: &str) -> Result<bool> {
        match self.find(id).await?.password_hash {
            Some(hash) => verify_password(password, &hash).await,
            None => Ok(true),
        }
    }

    /// Removes the password of a backpack without asking for it.
    pub async fn force_password_off(&self, id: &str) -> Result<()> {
        found(repository::set_password(&self.0.db, id, None, self.0.now()).await?)
    }

    /// Removes the password when it is the right one, and answers whether it is gone.
    pub async fn remove_password(&self, id: &str, password: &str) -> Result<bool> {
        let Some(hash) = self.find(id).await?.password_hash else { return Ok(true) };
        if !verify_password(password, &hash).await? {
            return Ok(false);
        }
        // A password set in the meantime was not the one checked, so it stays.
        Ok(repository::clear_password(&self.0.db, id, &hash, self.0.now()).await? > 0)
    }

    pub async fn set_contents(&self, id: &str, contents: Option<&str>) -> Result<()> {
        found(repository::set_contents(&self.0.db, id, contents, self.0.now()).await?)
    }

    pub async fn set_texture(&self, id: &str, texture: &str) -> Result<()> {
        found(repository::set_texture(&self.0.db, id, texture, self.0.now()).await?)
    }
}
