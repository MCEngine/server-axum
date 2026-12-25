//! Signing in, staying signed in, and the credentials of machines.

use axum::extract::FromRef;
use serde_json::json;

use super::actor::{Actor, Credential};
use super::password::{DECOY_HASH, hash_password, needs_rehash, verify_password};
use super::repository::{self, ApiTokenRecord, IdentityProvider, NewSession, NewTokenRow, SessionRecord};
use super::tokens::{Scope, mint_api_token, parse_api_token, sign_access_token, verify_access_token};
use crate::db::Db;
use crate::error::{Error, Result};
use crate::modules::identity::{IdentityService, NewAccount};
use crate::state::AppState;
use crate::util::digest::{constant_time_eq, sha256_hex};
use crate::util::ids::{secret_token, ulid};

/// How long a replaced refresh token may arrive again without ending its session.
const REUSE_GRACE_MS: i64 = 30_000;

#[derive(Clone)]
pub struct AuthService {
    app: AppState,
    identity: IdentityService,
}

impl FromRef<AppState> for AuthService {
    fn from_ref(app: &AppState) -> Self {
        Self { app: app.clone(), identity: IdentityService::from_ref(app) }
    }
}

pub struct Registration {
    pub account: NewAccount,
    pub password: String,
}

/// What a session remembers of where it was opened.
#[derive(Clone, Debug, Default)]
pub struct Device {
    pub label: Option<String>,
    pub user_agent: Option<String>,
    pub ip: Option<String>,
}

#[derive(Clone, Debug)]
pub struct IssuedSession {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: i64,
    pub session_id: String,
}

pub struct NewApiToken<'a> {
    pub owner_account_id: &'a str,
    pub created_by: &'a str,
    pub name: &'a str,
    pub scopes: &'a [String],
    pub expires_in_days: Option<i64>,
}

impl AuthService {
    pub async fn register(&self, registration: Registration, device: Device) -> Result<IssuedSession> {
        self.identity.assert_user_available(&registration.account).await?;
        let hash = hash_password(&registration.password).await?;
        let (tx, at) = (self.app.db.begin().await?, self.app.now());
        let account_id = IdentityService::create_user(&tx, &registration.account, at).await?;
        repository::set_password(&tx, &account_id, &hash, at).await?;
        let session = self.issue(&tx, &account_id, device).await?;
        tx.commit().await?;
        Ok(session)
    }

    pub async fn login(&self, email: &str, password: &str, device: Device) -> Result<IssuedSession> {
        let db = &self.app.db;
        let account_id = repository::find_account_by_email(db, email).await?;
        let stored = match &account_id {
            Some(account_id) => repository::find_password_hash(db, account_id).await?,
            None => None,
        };
        let is_right = verify_password(password, stored.as_deref().unwrap_or(DECOY_HASH)).await?;
        let (Some(account_id), Some(stored), true) = (account_id, stored, is_right) else {
            return Err(Error::unauthorized_because("invalid_credentials", "That email address or password is wrong."));
        };
        if needs_rehash(&stored) {
            repository::set_password(db, &account_id, &hash_password(password).await?, self.app.now()).await?;
        }
        self.issue(db, &account_id, device).await
    }

    /// Sets another password and signs every other device out.
    pub async fn change_password(&self, account_id: &str, session_id: &str, current: &str, next: &str) -> Result<()> {
        let stored = repository::find_password_hash(&self.app.db, account_id).await?;
        if !verify_password(current, stored.as_deref().unwrap_or(DECOY_HASH)).await? {
            return Err(Error::forbidden("wrong_password", "The current password is wrong."));
        }
        let hash = hash_password(next).await?;
        let (tx, at) = (self.app.db.begin().await?, self.app.now());
        repository::set_password(&tx, account_id, &hash, at).await?;
        repository::revoke_other_sessions(&tx, account_id, session_id, at).await?;
        Ok(tx.commit().await?)
    }

    /// Exchanges a refresh token for the next one.
    pub async fn refresh(&self, refresh_token: &str) -> Result<IssuedSession> {
        let (db, now) = (&self.app.db, self.app.now());
        let not_valid = || Error::unauthorized_because("invalid_refresh_token", "That refresh token is not valid.");
        let used_hash = sha256_hex(refresh_token);
        let Some(session) = repository::find_session_by_refresh_hash(db, &used_hash).await? else {
            self.end_if_stolen(&used_hash).await?;
            return Err(not_valid());
        };
        if session.revoked_at.is_some() {
            return Err(not_valid());
        }
        if session.expires_at <= now {
            repository::revoke_session(db, &session.id, now).await?;
            return Err(Error::unauthorized_because("session_expired", "This session has expired. Sign in again."));
        }
        let next = secret_token();
        let expires_at = now.plus_seconds(self.app.config.refresh_token_ttl_seconds);
        let next_hash = sha256_hex(&next);
        if repository::rotate_session(db, &session.id, (&used_hash, &next_hash), now, expires_at).await? == 0 {
            return Err(not_valid());
        }
        self.issued(&session.account_id, session.id, next)
    }

    /// Ends the session of a token that was already replaced: two parties hold it. Two tabs,
    /// or a client that lost an answer, send one again at once, which is no theft.
    async fn end_if_stolen(&self, used_hash: &str) -> Result<()> {
        let (db, now) = (&self.app.db, self.app.now());
        let session = repository::find_session_by_previous_hash(db, used_hash).await?;
        let stolen = session.filter(|session| {
            session.revoked_at.is_none() && now.millis() - session.last_used_at.millis() > REUSE_GRACE_MS
        });
        let Some(session) = stolen else { return Ok(()) };
        repository::revoke_session(db, &session.id, now).await?;
        Err(Error::unauthorized_because(
            "refresh_token_reused",
            "This session has been signed out because its token was used twice.",
        ))
    }

    /// Ends the session a refresh token belongs to, for a client whose access token expired.
    pub async fn logout_by_refresh_token(&self, refresh_token: &str) -> Result<()> {
        match repository::find_session_by_refresh_hash(&self.app.db, &sha256_hex(refresh_token)).await? {
            Some(session) => self.logout(&session.id).await,
            None => Ok(()),
        }
    }

    pub async fn logout(&self, session_id: &str) -> Result<()> {
        Ok(repository::revoke_session(&self.app.db, session_id, self.app.now()).await?)
    }

    pub async fn list_sessions(&self, account_id: &str) -> Result<Vec<SessionRecord>> {
        Ok(repository::list_sessions(&self.app.db, account_id).await?)
    }

    pub async fn revoke_session(&self, account_id: &str, session_id: &str) -> Result<()> {
        let session = repository::find_session(&self.app.db, session_id).await?;
        if session.is_none_or(|session| session.account_id != account_id) {
            return Err(Error::not_found("session_not_found", "No such session."));
        }
        self.logout(session_id).await
    }

    pub async fn link_identity(
        &self,
        account_id: &str,
        provider: IdentityProvider,
        provider_user_id: &str,
    ) -> Result<()> {
        match repository::find_identity(&self.app.db, provider, provider_user_id).await? {
            Some(linked) if linked.account_id == account_id => Ok(()),
            Some(_) => Err(Error::conflict(
                "identity_taken",
                "That account with the identity provider is already linked to a different namespace.",
            )),
            None => {
                let (db, now) = (&self.app.db, self.app.now());
                Ok(repository::insert_identity(db, &ulid(), account_id, provider, provider_user_id, now).await?)
            }
        }
    }

    pub async fn sign_in_with_identity(
        &self,
        provider: IdentityProvider,
        provider_user_id: &str,
        device: Device,
    ) -> Result<IssuedSession> {
        let linked = repository::find_identity(&self.app.db, provider, provider_user_id)
            .await?
            .ok_or_else(|| Error::not_found("identity_not_linked", "That identity is not linked to any account."))?;
        self.issue(&self.app.db, &linked.account_id, device).await
    }

    /// Unlinks an identity, unless it is the only way into the account.
    pub async fn unlink_identity(&self, account_id: &str, identity_id: &str) -> Result<()> {
        let db = &self.app.db;
        let linked = repository::find_identity_by_id(db, identity_id).await?;
        if linked.is_none_or(|linked| linked.account_id != account_id) {
            return Err(Error::not_found("identity_not_found", "No such linked identity."));
        }
        let has_password = repository::find_password_hash(db, account_id).await?.is_some();
        if !has_password && repository::list_identities(db, account_id).await?.len() <= 1 {
            return Err(Error::bad_request(
                "last_credential",
                "Set a password before removing your only linked identity.",
            ));
        }
        Ok(repository::delete_identity(db, identity_id).await?)
    }

    /// Mints an API token. The token in the answer exists nowhere else.
    pub async fn create_api_token(&self, new: NewApiToken<'_>) -> Result<(String, ApiTokenRecord)> {
        let mut names: Vec<&str> = Vec::new();
        for name in new.scopes {
            if !names.contains(&name.as_str()) {
                names.push(name);
            }
        }
        let unknown: Vec<_> = names.iter().copied().filter(|name| Scope::parse(name).is_none()).collect();
        if !unknown.is_empty() {
            return Err(Error::bad_request("unknown_scope", format!("Unknown scope: {}.", unknown.join(", ")))
                .with(json!({ "unknown": unknown })));
        }
        if names.is_empty() {
            return Err(Error::bad_request("no_scopes", "A token must carry at least one scope."));
        }
        let scopes: Vec<_> = names.into_iter().filter_map(Scope::parse).collect();
        let (id, minted, now) = (ulid(), mint_api_token(), self.app.now());
        let row = NewTokenRow {
            id: &id,
            owner_account_id: new.owner_account_id,
            name: new.name,
            prefix: &minted.prefix,
            hash: &minted.hash,
            scopes: &scopes,
            expires_at: new.expires_in_days.map(|days| now.plus_days(days)),
            created_by: new.created_by,
            at: now,
        };
        repository::insert_api_token(&self.app.db, row).await?;
        Ok((minted.token, self.api_token(&id).await?))
    }

    pub async fn list_api_tokens(&self, owner_account_id: &str) -> Result<Vec<ApiTokenRecord>> {
        Ok(repository::list_api_tokens(&self.app.db, owner_account_id).await?)
    }

    pub async fn revoke_api_token(&self, owner_account_id: &str, token_id: &str) -> Result<()> {
        if self.api_token(token_id).await?.owner_account_id != owner_account_id {
            return Err(no_such_token());
        }
        Ok(repository::revoke_api_token(&self.app.db, token_id, self.app.now()).await?)
    }

    /// Who a bearer credential belongs to, or nobody when it is not valid.
    pub async fn authenticate(&self, bearer: &str) -> Result<Option<Actor>> {
        match parse_api_token(bearer) {
            Some((prefix, hash)) => self.actor_of_token(prefix, &hash).await,
            None => self.actor_of_session(bearer).await,
        }
    }

    /// A valid signature is not enough: the session may have been revoked since.
    async fn actor_of_session(&self, bearer: &str) -> Result<Option<Actor>> {
        let Some(claims) = verify_access_token(&self.app.config.jwt_secret, bearer) else { return Ok(None) };
        let session = repository::find_session(&self.app.db, &claims.sid).await?;
        let is_open =
            session.is_some_and(|session| session.revoked_at.is_none() && session.expires_at > self.app.now());
        Ok(is_open.then_some(Actor { account_id: claims.sub, credential: Credential::Session { id: claims.sid } }))
    }

    async fn actor_of_token(&self, prefix: &str, hash: &str) -> Result<Option<Actor>> {
        let (db, now) = (&self.app.db, self.app.now());
        let candidates = repository::find_api_tokens_by_prefix(db, prefix).await?;
        let Some(token) = candidates.into_iter().find(|token| constant_time_eq(&token.token_hash, hash)) else {
            return Ok(None);
        };
        if token.revoked_at.is_some() || token.expires_at.is_some_and(|expires_at| expires_at <= now) {
            return Ok(None);
        }
        repository::touch_api_token(db, &token.id, now).await?;
        let scopes = token.known_scopes();
        Ok(Some(Actor { account_id: token.owner_account_id, credential: Credential::Token { id: token.id, scopes } }))
    }

    async fn api_token(&self, id: &str) -> Result<ApiTokenRecord> {
        repository::find_api_token(&self.app.db, id).await?.ok_or_else(no_such_token)
    }

    async fn issue(&self, db: &Db, account_id: &str, device: Device) -> Result<IssuedSession> {
        let (id, refresh_token, now) = (ulid(), secret_token(), self.app.now());
        let session = NewSession {
            id: &id,
            account_id,
            refresh_token_hash: &sha256_hex(&refresh_token),
            device_label: device.label.as_deref(),
            user_agent: device.user_agent.as_deref(),
            ip: device.ip.as_deref(),
            at: now,
            expires_at: now.plus_seconds(self.app.config.refresh_token_ttl_seconds),
        };
        repository::insert_session(db, session).await?;
        self.issued(account_id, id, refresh_token)
    }

    fn issued(&self, account_id: &str, session_id: String, refresh_token: String) -> Result<IssuedSession> {
        let config = &self.app.config;
        let expires_in = config.access_token_ttl_seconds;
        let access_token = sign_access_token(&config.jwt_secret, account_id, &session_id, expires_in)?;
        Ok(IssuedSession { access_token, refresh_token, expires_in, session_id })
    }
}

fn no_such_token() -> Error {
    Error::not_found("token_not_found", "No such token.")
}
