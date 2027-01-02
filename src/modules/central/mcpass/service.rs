//! What the MCPass plugin may do with passes and their definitions.

use axum::extract::FromRef;

use super::repository::{self, DefinitionRecord, LevelPrice, PassKey, PassRecord};
use crate::error::{Error, Result};
use crate::modules::central::http::AccountKey;
use crate::modules::central::universe::ensure_account;
use crate::state::AppState;
use crate::util::clock::Timestamp;

#[derive(Clone)]
pub struct PassService(AppState);

impl FromRef<AppState> for PassService {
    fn from_ref(app: &AppState) -> Self {
        Self(app.clone())
    }
}

fn no_such_pass() -> Error {
    Error::not_found("pass_not_found", "This account has no such pass.")
}

fn no_such_definition() -> Error {
    Error::not_found("pass_definition_not_found", "No such pass definition.")
}

/// Fails with `missing` when a change found no row.
fn found(rows: u64, missing: fn() -> Error) -> Result<()> {
    if rows == 0 { Err(missing()) } else { Ok(()) }
}

impl PassService {
    /// Gives an account a pass, which starts inactive and empty.
    pub async fn grant(&self, pass: &PassKey) -> Result<()> {
        let (tx, at) = (self.0.db.begin().await?, self.0.now());
        ensure_account(&tx, &pass.owner, at).await?;
        repository::insert_pass(&tx, pass, at).await?;
        Ok(tx.commit().await?)
    }

    pub async fn list(&self, owner: &AccountKey) -> Result<Vec<PassRecord>> {
        Ok(repository::list_passes(&self.0.db, owner).await?)
    }

    pub async fn find(&self, pass: &PassKey) -> Result<PassRecord> {
        repository::find_pass(&self.0.db, pass).await?.ok_or_else(no_such_pass)
    }

    pub async fn active(&self, owner: &AccountKey) -> Result<PassRecord> {
        repository::find_active_pass(&self.0.db, owner)
            .await?
            .ok_or_else(|| Error::not_found("no_active_pass", "This account has no active pass."))
    }

    /// Looks first, so a pass the account does not have leaves the active one alone. A pass
    /// is never taken away, so it is still there afterwards.
    pub async fn activate(&self, pass: &PassKey) -> Result<()> {
        self.find(pass).await?;
        Ok(repository::activate(&self.0.db, pass, self.0.now()).await?)
    }

    pub async fn deactivate(&self, owner: &AccountKey) -> Result<()> {
        Ok(repository::deactivate(&self.0.db, owner, self.0.now()).await?)
    }

    pub async fn add_points(&self, pass: &PassKey, amount: i64) -> Result<()> {
        found(repository::add_points(&self.0.db, pass, amount, self.0.now()).await?, no_such_pass)
    }

    pub async fn set_points(&self, pass: &PassKey, points: i64) -> Result<()> {
        found(repository::set_points(&self.0.db, pass, points, self.0.now()).await?, no_such_pass)
    }

    pub async fn set_end(&self, pass: &PassKey, ends_at: Option<Timestamp>) -> Result<()> {
        found(repository::set_end(&self.0.db, pass, ends_at, self.0.now()).await?, no_such_pass)
    }

    /// Moves a pass to another level only from the expected one, so two purchases of the
    /// same level are never both paid for.
    pub async fn move_level(&self, pass: &PassKey, expected: i64, level: i64) -> Result<()> {
        if repository::move_level(&self.0.db, pass, expected, level, self.0.now()).await? > 0 {
            return Ok(());
        }
        self.find(pass).await?;
        Err(Error::conflict("level_changed", "The pass is not at the expected level."))
    }

    pub async fn save_definition(&self, id: &str, head_texture: &str) -> Result<()> {
        Ok(repository::save_definition(&self.0.db, id, head_texture, self.0.now()).await?)
    }

    pub async fn definitions(&self) -> Result<Vec<DefinitionRecord>> {
        Ok(repository::list_definitions(&self.0.db).await?)
    }

    pub async fn definition(&self, id: &str) -> Result<DefinitionRecord> {
        repository::find_definition(&self.0.db, id).await?.ok_or_else(no_such_definition)
    }

    pub async fn set_price(&self, id: &str, price: LevelPrice) -> Result<()> {
        found(repository::set_price(&self.0.db, id, price, self.0.now()).await?, no_such_definition)
    }

    pub async fn rename(&self, id: &str, name: &str) -> Result<()> {
        found(repository::rename(&self.0.db, id, name, self.0.now()).await?, no_such_definition)
    }

    /// Looks for the definition itself, because MySQL ignores the reference of a page.
    pub async fn save_items(&self, id: &str, page: i64, contents: &str) -> Result<()> {
        self.definition(id).await?;
        Ok(repository::save_items(&self.0.db, id, page, contents, self.0.now()).await?)
    }

    pub async fn items(&self, id: &str, page: i64) -> Result<String> {
        repository::find_items(&self.0.db, id, page)
            .await?
            .ok_or_else(|| Error::not_found("pass_page_not_found", "This pass has no such page."))
    }

    pub async fn last_page(&self, id: &str) -> Result<i64> {
        Ok(repository::last_page(&self.0.db, id).await?)
    }
}
