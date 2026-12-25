//! The session lock: one server at a time holds an account.

use serde::{Deserialize, Serialize};

use super::accounts::ensure_account;
use crate::db::{Db, Error, insert, sql, update};
use crate::error::Error as ApiError;
use crate::modules::central::http::AccountKey;
use crate::util::clock::Timestamp;

/// Who holds an account, since when.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionLock {
    pub server_id: String,
    pub locked_at: Timestamp,
}

/// The answer to a server that works on an account without holding its lock.
pub fn session_lost() -> ApiError {
    ApiError::conflict("session_lost", "This server does not hold the session of this account.")
}

/// Asks for the lock and answers who holds it now: this server when the lock was free, its
/// own, or older than `stale_seconds`.
pub async fn acquire(
    db: &Db,
    key: &AccountKey,
    server_id: &str,
    stale_seconds: i64,
    now: Timestamp,
) -> Result<SessionLock, Error> {
    let tx = db.begin().await?;
    ensure_account(&tx, key, now).await?;

    let own_or_stale = sql("account_type = ? and account_uuid = ? and (server_id = ? or locked_at <= ?)")
        .bind(&key.account_type)
        .bind(&key.account_uuid)
        .bind(server_id)
        .bind(now.plus_seconds(-stale_seconds));
    let take = update("universe_account_session", own_or_stale).set("server_id", server_id).set("locked_at", now);
    if tx.execute(take).await? > 0 {
        tx.commit().await?;
        return Ok(SessionLock { server_id: server_id.to_owned(), locked_at: now });
    }

    // Leaves the lock of another server as it is, but keeps it from ending before it is read.
    let create = insert("universe_account_session")
        .set("account_type", &key.account_type)
        .set("account_uuid", &key.account_uuid)
        .set("server_id", server_id)
        .set("locked_at", now)
        .or_update(&["account_type", "account_uuid"], &["account_type"]);
    tx.execute(create).await?;
    let holder = sql("select server_id, locked_at from universe_account_session")
        .push(" where account_type = ? and account_uuid = ?")
        .bind(&key.account_type)
        .bind(&key.account_uuid);
    let holder = tx.fetch_one(holder).await?;
    tx.commit().await?;
    Ok(holder)
}

/// Refreshes the lock of this server. It never takes one, so a server that lost its lock
/// learns so.
pub async fn renew(db: &Db, key: &AccountKey, server_id: &str, now: Timestamp) -> Result<Option<SessionLock>, Error> {
    let own = sql("account_type = ? and account_uuid = ? and server_id = ?");
    let own = own.bind(&key.account_type).bind(&key.account_uuid).bind(server_id);
    let is_held = db.execute(update("universe_account_session", own).set("locked_at", now)).await? > 0;
    Ok(is_held.then(|| SessionLock { server_id: server_id.to_owned(), locked_at: now }))
}

/// Ends the lock of this server. Answers false when it held none.
pub async fn release(db: &Db, key: &AccountKey, server_id: &str) -> Result<bool, Error> {
    let release =
        sql("delete from universe_account_session where account_type = ? and account_uuid = ? and server_id = ?")
            .bind(&key.account_type)
            .bind(&key.account_uuid)
            .bind(server_id);
    Ok(db.execute(release).await? > 0)
}
