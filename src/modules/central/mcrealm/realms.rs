//! Realms, with one name each, and the worlds in them. A realm is never deleted.

use serde::{Deserialize, Serialize};

use crate::db::{Db, insert, is_unique_violation, sql, update};
use crate::error::{Error, Result};
use crate::modules::central::http::AccountKey;
use crate::modules::central::universe::{ensure_account, require_world};
use crate::util::clock::Timestamp;

/// A realm as the routes show it. Only a personal one has an owner.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Realm {
    pub id: String,
    pub realm_type: String,
    pub realm_name: String,
    pub display_name: String,
    /// `open` or `closed`. A closed realm refuses access and keeps everything in it.
    pub status: String,
    pub account_type: Option<String>,
    pub account_uuid: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

pub struct NewRealm {
    pub id: String,
    pub realm_type: String,
    pub realm_name: String,
    pub display_name: String,
    pub owner: Option<AccountKey>,
}

pub struct RealmEdit {
    pub realm_name: Option<String>,
    pub display_name: Option<String>,
}

const REALMS: &str = "select r.id, t.system_code as realm_type, p.realm_name, p.display_name, p.status, \
    r.account_type, r.account_uuid, r.created_at, p.updated_at from mcrealm_realms r \
    join mcrealm_realm_property p on p.realm_id = r.id join mcrealm_realm_types t on t.id = r.realm_type_id";

pub async fn list(db: &Db) -> Result<Vec<Realm>> {
    Ok(db.fetch_all(sql(REALMS).push(" order by p.realm_name")).await?)
}

pub async fn require_realm(db: &Db, id: &str) -> Result<Realm> {
    db.fetch_optional(sql(REALMS).push(" where r.id = ?").bind(id)).await?.ok_or_else(no_such_realm)
}

pub async fn create(db: &Db, new: &NewRealm, at: Timestamp) -> Result<Realm> {
    #[derive(Deserialize)]
    struct TypeId {
        id: i64,
    }

    let realm_type = sql("select id from mcrealm_realm_types where system_code = ?").bind(&new.realm_type);
    let realm_type = db.fetch_optional::<TypeId>(realm_type).await?;
    let realm_type = realm_type.ok_or_else(|| Error::not_found("realm_type_not_found", "No such realm type."))?;

    let tx = db.begin().await?;
    if let Some(owner) = &new.owner {
        ensure_account(&tx, owner, at).await?;
    }
    let realm = insert("mcrealm_realms")
        .set("id", &new.id)
        .set("realm_type_id", realm_type.id)
        .set("account_type", new.owner.as_ref().map(|owner| &owner.account_type))
        .set("account_uuid", new.owner.as_ref().map(|owner| &owner.account_uuid))
        .set("created_at", at)
        .set("updated_at", at);
    tx.execute(realm).await.map_err(|error| taken(error, "realm_exists", "A realm with this id already exists."))?;
    let property = insert("mcrealm_realm_property")
        .set("realm_id", &new.id)
        .set("realm_name", &new.realm_name)
        .set("display_name", &new.display_name)
        .set("created_at", at)
        .set("updated_at", at);
    tx.execute(property).await.map_err(name_taken)?;
    let realm = require_realm(&tx, &new.id).await?;
    tx.commit().await?;
    Ok(realm)
}

pub async fn edit(db: &Db, id: &str, edit: RealmEdit, at: Timestamp) -> Result<Realm> {
    let tx = db.begin().await?;
    let property = update("mcrealm_realm_property", sql("realm_id = ?").bind(id))
        .set_some("realm_name", edit.realm_name)
        .set_some("display_name", edit.display_name)
        .set("updated_at", at);
    if tx.execute(property).await.map_err(name_taken)? == 0 {
        return Err(no_such_realm());
    }
    tx.execute(update("mcrealm_realms", sql("id = ?").bind(id)).set("updated_at", at)).await?;
    let realm = require_realm(&tx, id).await?;
    tx.commit().await?;
    Ok(realm)
}

/// Opens or closes a realm.
pub async fn set_status(db: &Db, id: &str, status: &str, at: Timestamp) -> Result<Realm> {
    let change =
        update("mcrealm_realm_property", sql("realm_id = ?").bind(id)).set("status", status).set("updated_at", at);
    db.execute(change).await?;
    require_realm(db, id).await
}

/// Puts a world in a realm, and so out of any other.
pub async fn assign_world(db: &Db, realm_id: &str, world_id: &str, at: Timestamp) -> Result<()> {
    require_realm(db, realm_id).await?;
    require_world(db, world_id).await?;
    let row = insert("mcrealm_realm_world")
        .set("world_id", world_id)
        .set("realm_id", realm_id)
        .set("created_at", at)
        .or_update(&["world_id"], &["realm_id", "created_at"]);
    db.execute(row).await?;
    Ok(())
}

pub async fn unassign_world(db: &Db, realm_id: &str, world_id: &str) -> Result<()> {
    let remove =
        sql("delete from mcrealm_realm_world where realm_id = ? and world_id = ?").bind(realm_id).bind(world_id);
    if db.execute(remove).await? == 0 {
        return Err(Error::not_found("world_not_in_realm", "This world is not in this realm."));
    }
    Ok(())
}

pub async fn realm_of_world(db: &Db, world_id: &str) -> Result<Realm> {
    let realm =
        sql(REALMS).push(" join mcrealm_realm_world w on w.realm_id = r.id where w.world_id = ?").bind(world_id);
    let realm = db.fetch_optional(realm).await?;
    realm.ok_or_else(|| Error::not_found("world_not_in_realm", "This world is in no realm."))
}

fn no_such_realm() -> Error {
    Error::not_found("realm_not_found", "No such realm.")
}

fn name_taken(error: crate::db::Error) -> Error {
    taken(error, "realm_name_taken", "Another realm has this name.")
}

fn taken(error: crate::db::Error, code: &'static str, message: &str) -> Error {
    if is_unique_violation(&error) { Error::conflict(code, message) } else { error.into() }
}
