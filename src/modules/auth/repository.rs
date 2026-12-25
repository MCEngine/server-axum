//! Every statement of the auth module.

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::tokens::Scope;
use crate::db::{Db, Error, insert, sql, update};
use crate::util::clock::Timestamp;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IdentityProvider {
    Github,
    Google,
    Discord,
}

impl IdentityProvider {
    pub fn name(self) -> &'static str {
        match self {
            Self::Github => "github",
            Self::Google => "google",
            Self::Discord => "discord",
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct SessionRecord {
    pub id: String,
    pub account_id: String,
    pub device_label: Option<String>,
    pub user_agent: Option<String>,
    pub ip_last_seen: Option<String>,
    pub created_at: Timestamp,
    pub last_used_at: Timestamp,
    pub expires_at: Timestamp,
    pub revoked_at: Option<Timestamp>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ApiTokenRecord {
    pub id: String,
    pub owner_account_id: String,
    /// Who minted it, which is the only record of that.
    pub created_by: String,
    pub name: String,
    pub token_prefix: String,
    pub token_hash: String,
    /// A JSON list of scope names, as text.
    pub scopes: String,
    pub expires_at: Option<Timestamp>,
    pub last_used_at: Option<Timestamp>,
    pub revoked_at: Option<Timestamp>,
    pub created_at: Timestamp,
}

impl ApiTokenRecord {
    /// The scopes this server knows. One from a newer version grants nothing.
    pub fn known_scopes(&self) -> Vec<Scope> {
        let names: Vec<String> = serde_json::from_str(&self.scopes).unwrap_or_default();
        names.iter().filter_map(|name| Scope::parse(name)).collect()
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct LinkedIdentity {
    pub account_id: String,
}

pub struct NewSession<'a> {
    pub id: &'a str,
    pub account_id: &'a str,
    pub refresh_token_hash: &'a str,
    pub device_label: Option<&'a str>,
    pub user_agent: Option<&'a str>,
    pub ip: Option<&'a str>,
    pub at: Timestamp,
    pub expires_at: Timestamp,
}

pub struct NewTokenRow<'a> {
    pub id: &'a str,
    pub owner_account_id: &'a str,
    pub name: &'a str,
    pub prefix: &'a str,
    pub hash: &'a str,
    pub scopes: &'a [Scope],
    pub expires_at: Option<Timestamp>,
    pub created_by: &'a str,
    pub at: Timestamp,
}

const SESSION: &str = "select id, account_id, device_label, user_agent, ip_last_seen, created_at, last_used_at, \
    expires_at, revoked_at from sessions";
const TOKEN: &str = "select id, owner_account_id, created_by, name, token_prefix, token_hash, scopes, expires_at, \
    last_used_at, revoked_at, created_at from api_tokens";
const IDENTITY: &str = "select account_id from identities";

pub async fn find_password_hash(db: &Db, account_id: &str) -> Result<Option<String>, Error> {
    #[derive(Deserialize)]
    struct Row {
        password_hash: String,
    }
    let query = sql("select password_hash from credentials where account_id = ?").bind(account_id);
    Ok(db.fetch_optional::<Row>(query).await?.map(|row| row.password_hash))
}

pub async fn set_password(db: &Db, account_id: &str, hash: &str, at: Timestamp) -> Result<(), Error> {
    let row = insert("credentials").set("account_id", account_id).set("password_hash", hash);
    let columns = ["password_hash", "password_updated_at"];
    db.execute(row.set("password_updated_at", at).or_update(&["account_id"], &columns)).await.map(drop)
}

pub async fn find_account_by_email(db: &Db, email: &str) -> Result<Option<String>, Error> {
    #[derive(Deserialize)]
    struct Row {
        account_id: String,
    }
    let query = sql("select account_id from account_emails where email = ?").bind(email);
    Ok(db.fetch_optional::<Row>(query).await?.map(|row| row.account_id))
}

pub async fn find_identity(
    db: &Db,
    provider: IdentityProvider,
    provider_user_id: &str,
) -> Result<Option<LinkedIdentity>, Error> {
    let query = sql(IDENTITY).push(" where provider = ? and provider_user_id = ?");
    db.fetch_optional(query.bind(provider.name()).bind(provider_user_id)).await
}

pub async fn find_identity_by_id(db: &Db, id: &str) -> Result<Option<LinkedIdentity>, Error> {
    db.fetch_optional(sql(IDENTITY).push(" where id = ?").bind(id)).await
}

pub async fn list_identities(db: &Db, account_id: &str) -> Result<Vec<LinkedIdentity>, Error> {
    db.fetch_all(sql(IDENTITY).push(" where account_id = ?").bind(account_id)).await
}

pub async fn insert_identity(
    db: &Db,
    id: &str,
    account_id: &str,
    provider: IdentityProvider,
    provider_user_id: &str,
    at: Timestamp,
) -> Result<(), Error> {
    let row = insert("identities").set("id", id).set("account_id", account_id).set("provider", provider.name());
    db.execute(row.set("provider_user_id", provider_user_id).set("created_at", at)).await.map(drop)
}

pub async fn delete_identity(db: &Db, id: &str) -> Result<(), Error> {
    db.execute(sql("delete from identities where id = ?").bind(id)).await.map(drop)
}

pub async fn insert_session(db: &Db, new: NewSession<'_>) -> Result<(), Error> {
    let row = insert("sessions")
        .set("id", new.id)
        .set("account_id", new.account_id)
        .set("refresh_token_hash", new.refresh_token_hash)
        .set("device_label", new.device_label)
        .set("user_agent", new.user_agent)
        .set("ip_last_seen", new.ip)
        .set("created_at", new.at)
        .set("last_used_at", new.at)
        .set("expires_at", new.expires_at);
    db.execute(row).await.map(drop)
}

pub async fn find_session_by_refresh_hash(db: &Db, hash: &str) -> Result<Option<SessionRecord>, Error> {
    db.fetch_optional(sql(SESSION).push(" where refresh_token_hash = ?").bind(hash)).await
}

/// The session whose token was replaced by the last refresh.
pub async fn find_session_by_previous_hash(db: &Db, hash: &str) -> Result<Option<SessionRecord>, Error> {
    db.fetch_optional(sql(SESSION).push(" where previous_refresh_token_hash = ?").bind(hash)).await
}

pub async fn find_session(db: &Db, id: &str) -> Result<Option<SessionRecord>, Error> {
    db.fetch_optional(sql(SESSION).push(" where id = ?").bind(id)).await
}

/// The sessions still signed in, last used first.
pub async fn list_sessions(db: &Db, account_id: &str) -> Result<Vec<SessionRecord>, Error> {
    let query = sql(SESSION).push(" where account_id = ? and revoked_at is null order by last_used_at desc");
    db.fetch_all(query.bind(account_id)).await
}

/// Replaces the refresh token of an open session. Answers no row when another request
/// used the token or ended the session first.
pub async fn rotate_session(
    db: &Db,
    id: &str,
    (used_hash, next_hash): (&str, &str),
    at: Timestamp,
    expires_at: Timestamp,
) -> Result<u64, Error> {
    let open = sql("id = ? and refresh_token_hash = ? and revoked_at is null").bind(id).bind(used_hash);
    let session = update("sessions", open).set("refresh_token_hash", next_hash);
    let session = session.set("previous_refresh_token_hash", used_hash);
    db.execute(session.set("last_used_at", at).set("expires_at", expires_at)).await
}

pub async fn revoke_session(db: &Db, id: &str, at: Timestamp) -> Result<(), Error> {
    db.execute(update("sessions", sql("id = ?").bind(id)).set("revoked_at", at)).await.map(drop)
}

pub async fn revoke_other_sessions(db: &Db, account_id: &str, kept_id: &str, at: Timestamp) -> Result<(), Error> {
    let open = sql("account_id = ? and id <> ? and revoked_at is null").bind(account_id).bind(kept_id);
    db.execute(update("sessions", open).set("revoked_at", at)).await.map(drop)
}

pub async fn insert_api_token(db: &Db, new: NewTokenRow<'_>) -> Result<(), Error> {
    let scopes: Vec<_> = new.scopes.iter().map(|scope| scope.name()).collect();
    let row = insert("api_tokens")
        .set("id", new.id)
        .set("owner_account_id", new.owner_account_id)
        .set("name", new.name)
        .set("token_prefix", new.prefix)
        .set("token_hash", new.hash)
        .set("scopes", json!(scopes))
        .set("expires_at", new.expires_at)
        .set("created_by", new.created_by)
        .set("created_at", new.at);
    db.execute(row).await.map(drop)
}

pub async fn find_api_tokens_by_prefix(db: &Db, prefix: &str) -> Result<Vec<ApiTokenRecord>, Error> {
    db.fetch_all(sql(TOKEN).push(" where token_prefix = ?").bind(prefix)).await
}

/// The tokens still in force, newest first.
pub async fn list_api_tokens(db: &Db, owner_account_id: &str) -> Result<Vec<ApiTokenRecord>, Error> {
    let query = sql(TOKEN).push(" where owner_account_id = ? and revoked_at is null order by created_at desc");
    db.fetch_all(query.bind(owner_account_id)).await
}

pub async fn find_api_token(db: &Db, id: &str) -> Result<Option<ApiTokenRecord>, Error> {
    db.fetch_optional(sql(TOKEN).push(" where id = ?").bind(id)).await
}

pub async fn touch_api_token(db: &Db, id: &str, at: Timestamp) -> Result<(), Error> {
    db.execute(update("api_tokens", sql("id = ?").bind(id)).set("last_used_at", at)).await.map(drop)
}

pub async fn revoke_api_token(db: &Db, id: &str, at: Timestamp) -> Result<(), Error> {
    db.execute(update("api_tokens", sql("id = ?").bind(id)).set("revoked_at", at)).await.map(drop)
}
