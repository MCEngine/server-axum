//! Every statement about memberships.

use serde::{Deserialize, Serialize};

use crate::db::{Db, Error, Sql, insert, sql, update};
use crate::util::clock::Timestamp;

pub struct Owner {
    pub account_type: String,
    pub account_uuid: String,
}

/// The plugin calls the end `ended_time`.
#[derive(Deserialize, Serialize)]
pub struct Membership {
    account_type: String,
    account_uuid: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(rename(serialize = "ended_time"))]
    ended_at: Option<Timestamp>,
    updated_at: Timestamp,
}

const MEMBERSHIP: &str = "select account_type, account_uuid, type, ended_at, updated_at from mcmembership_memberships";
const KEY: &str = "account_type = ? and account_uuid = ? and type = ?";

fn of(statement: String, owner: &Owner) -> Sql {
    sql(statement).bind(&owner.account_type).bind(&owner.account_uuid)
}

pub async fn save(
    db: &Db,
    owner: Owner,
    kind: String,
    ended_at: Option<Timestamp>,
    at: Timestamp,
) -> Result<Membership, Error> {
    let row = insert("mcmembership_memberships")
        .set("account_type", &owner.account_type)
        .set("account_uuid", &owner.account_uuid)
        .set("type", &kind)
        .set("ended_at", ended_at)
        .set("updated_at", at)
        .or_update(&["account_type", "account_uuid", "type"], &["ended_at", "updated_at"]);
    db.execute(row).await?;
    let Owner { account_type, account_uuid } = owner;
    Ok(Membership { account_type, account_uuid, kind, ended_at, updated_at: at })
}

pub async fn find(db: &Db, owner: &Owner, kind: &str) -> Result<Option<Membership>, Error> {
    db.fetch_optional(of(format!("{MEMBERSHIP} where {KEY}"), owner).bind(kind)).await
}

pub async fn list(db: &Db, owner: &Owner) -> Result<Vec<Membership>, Error> {
    db.fetch_all(of(format!("{MEMBERSHIP} where account_type = ? and account_uuid = ? order by type"), owner)).await
}

/// Moves a membership to the archive. False when there was none.
pub async fn archive(db: &Db, owner: &Owner, kind: &str, at: Timestamp) -> Result<bool, Error> {
    let tx = db.begin().await?;
    // Locks the row, so of two servers that archive it at once only one finds it.
    let lock = update("mcmembership_memberships", of(KEY.to_owned(), owner).bind(kind)).set("updated_at", at);
    if tx.execute(lock).await? == 0 {
        return Ok(false);
    }
    let Some(held) = find(&tx, owner, kind).await? else { return Ok(false) };
    let row = insert("mcmembership_archived")
        .set("account_type", held.account_type)
        .set("account_uuid", held.account_uuid)
        .set("type", kind)
        .set("ended_at", held.ended_at)
        .set("archived_at", at);
    tx.execute(row).await?;
    tx.execute(of(format!("delete from mcmembership_memberships where {KEY}"), owner).bind(kind)).await?;
    tx.commit().await?;
    Ok(true)
}
