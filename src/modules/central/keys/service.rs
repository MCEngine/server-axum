//! Issues, lists and revokes scoped central keys, and finds the one a request names.

use axum::extract::FromRef;

use super::key_material::KeyMaterial;
use super::repository::{self, ActiveApiKey, ApiKeyRecord};
use crate::error::Result;
use crate::state::AppState;

/// How often the last use of one key is written, at most.
const TOUCH_INTERVAL_MS: i64 = 60_000;

pub struct IssuedKey {
    pub id: String,
    /// The whole private key. It is shown once and never stored.
    pub key: String,
}

#[derive(Clone)]
pub struct ApiKeyService(AppState);

impl FromRef<AppState> for ApiKeyService {
    fn from_ref(app: &AppState) -> Self {
        Self(app.clone())
    }
}

impl ApiKeyService {
    /// Nothing when another key already has this name.
    pub async fn issue(&self, name: &str, scopes: &[String]) -> Result<Option<IssuedKey>> {
        let (material, db, now) = (KeyMaterial::generate(), &self.0.db, self.0.now());
        let is_stored = repository::insert_key(db, &material.id, name, &material.public_key(), scopes, now).await?;
        Ok(is_stored.then(|| IssuedKey { key: material.format(), id: material.id }))
    }

    pub async fn list(&self) -> Result<Vec<ApiKeyRecord>> {
        Ok(repository::list(&self.0.db).await?)
    }

    /// Whether a key in force had this name.
    pub async fn revoke(&self, name: &str) -> Result<bool> {
        Ok(repository::revoke(&self.0.db, name, self.0.now()).await?)
    }

    pub async fn active(&self, id: &str) -> Result<Option<ActiveApiKey>> {
        Ok(repository::find_active(&self.0.db, id).await?)
    }

    pub async fn mark_used(&self, key: &ApiKeyRecord) -> Result<()> {
        let now = self.0.now();
        if key.last_used_at.is_none_or(|last| now.millis() - last.millis() >= TOUCH_INTERVAL_MS) {
            repository::touch(&self.0.db, &key.id, now).await?;
        }
        Ok(())
    }
}
