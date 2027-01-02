//! Every statement of the MCBackpack family.

use serde::Deserialize;

use crate::db::{Db, Error, Update, insert, sql, update};
use crate::modules::central::http::AccountKey;
use crate::util::clock::Timestamp;

#[derive(Debug, Deserialize)]
pub struct BackpackRecord {
    pub id: String,
    pub texture: String,
    /// Never answered: a caller learns only whether there is one.
    pub password_hash: Option<String>,
    pub size: i64,
    pub contents: Option<String>,
    pub account_type: Option<String>,
    pub account_uuid: Option<String>,
}

pub struct NewBackpack {
    pub id: String,
    pub texture: String,
    pub size: i64,
    /// Nobody, until somebody claims it.
    pub owner: Option<AccountKey>,
}

const BACKPACK: &str =
    "select id, texture, password_hash, size, contents, account_type, account_uuid from mcbackpack_backpacks";

fn change(id: &str, at: Timestamp) -> Update {
    update("mcbackpack_backpacks", sql("id = ?").bind(id)).set("updated_at", at)
}

/// Adds a backpack, and leaves one that is already there alone.
pub async fn insert_backpack(db: &Db, new: &NewBackpack, at: Timestamp) -> Result<(), Error> {
    let row = insert("mcbackpack_backpacks")
        .set("id", &new.id)
        .set("texture", &new.texture)
        .set("size", new.size)
        .set("account_type", new.owner.as_ref().map(|owner| &owner.account_type))
        .set("account_uuid", new.owner.as_ref().map(|owner| &owner.account_uuid))
        .set("created_at", at)
        .set("updated_at", at)
        .or_ignore(&["id"]);
    db.execute(row).await.map(drop)
}

pub async fn find(db: &Db, id: &str) -> Result<Option<BackpackRecord>, Error> {
    db.fetch_optional(sql(BACKPACK).push(" where id = ?").bind(id)).await
}

/// The backpacks of an account, oldest first.
pub async fn list(db: &Db, owner: &AccountKey, limit: i64) -> Result<Vec<BackpackRecord>, Error> {
    let owned = sql(BACKPACK).push(" where account_type = ? and account_uuid = ? order by created_at, id limit ?");
    db.fetch_all(owned.bind(&owner.account_type).bind(&owner.account_uuid).bind(limit)).await
}

/// Gives a backpack an owner while it has none. This and every change below answer how
/// many backpacks they found.
pub async fn claim(db: &Db, id: &str, owner: &AccountKey, at: Timestamp) -> Result<u64, Error> {
    let unowned = update("mcbackpack_backpacks", sql("id = ? and account_type is null").bind(id));
    let change = unowned.set("account_type", &owner.account_type).set("account_uuid", &owner.account_uuid);
    db.execute(change.set("updated_at", at)).await
}

pub async fn set_password(db: &Db, id: &str, hash: Option<&str>, at: Timestamp) -> Result<u64, Error> {
    db.execute(change(id, at).set("password_hash", hash)).await
}

/// Clears the password only while it is still the one with this hash.
pub async fn clear_password(db: &Db, id: &str, hash: &str, at: Timestamp) -> Result<u64, Error> {
    let same = sql("id = ? and password_hash = ?").bind(id).bind(hash);
    let change = update("mcbackpack_backpacks", same).set("password_hash", None::<&str>).set("updated_at", at);
    db.execute(change).await
}

/// Gives a server the lock of a backpack that is free, its own, or locked no later than
/// `stale_at`.
pub async fn lock(db: &Db, id: &str, server_id: &str, stale_at: Timestamp, now: Timestamp) -> Result<u64, Error> {
    let open = sql("id = ? and (lock_server_id is null or lock_server_id = ? or locked_at <= ?)");
    let open = open.bind(id).bind(server_id).bind(stale_at);
    let take = update("mcbackpack_backpacks", open).set("lock_server_id", server_id).set("locked_at", now);
    db.execute(take).await
}

fn locked_by(id: &str, server_id: &str) -> Update {
    update("mcbackpack_backpacks", sql("id = ? and lock_server_id = ?").bind(id).bind(server_id))
}

/// Refreshes the lock of this server, and never takes one.
pub async fn renew_lock(db: &Db, id: &str, server_id: &str, now: Timestamp) -> Result<u64, Error> {
    db.execute(locked_by(id, server_id).set("locked_at", now)).await
}

pub async fn unlock(db: &Db, id: &str, server_id: &str) -> Result<(), Error> {
    db.execute(locked_by(id, server_id).set("lock_server_id", None::<&str>)).await.map(drop)
}

/// Stores the contents only while this server holds the lock.
pub async fn set_contents(
    db: &Db,
    id: &str,
    contents: Option<&str>,
    server_id: &str,
    is_released: bool,
    at: Timestamp,
) -> Result<u64, Error> {
    let holder = (!is_released).then_some(server_id);
    let change = locked_by(id, server_id).set("contents", contents).set("lock_server_id", holder);
    db.execute(change.set("updated_at", at)).await
}

/// Deletes the backpack only while this server holds the lock.
pub async fn delete(db: &Db, id: &str, server_id: &str) -> Result<u64, Error> {
    let held = sql("delete from mcbackpack_backpacks where id = ? and lock_server_id = ?");
    db.execute(held.bind(id).bind(server_id)).await
}

pub async fn set_texture(db: &Db, id: &str, texture: &str, at: Timestamp) -> Result<u64, Error> {
    db.execute(change(id, at).set("texture", texture)).await
}
