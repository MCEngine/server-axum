//! The instances of a network.

use serde::{Deserialize, Serialize};

use super::liveness::stale_since;
use crate::db::{Db, Error, Sql, insert, sql, update};
use crate::util::clock::Timestamp;

/// An instance, and how many worlds it has loaded.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Instance {
    pub server_id: String,
    pub name: String,
    pub host: String,
    pub port: i64,
    pub max_worlds: i64,
    pub heartbeat_at: Timestamp,
    pub loaded_worlds: i64,
}

pub struct Registration {
    pub name: String,
    pub host: String,
    pub port: i64,
    pub max_worlds: i64,
}

fn instances(now: Timestamp) -> Sql {
    sql("select i.server_id, i.name, i.host, i.port, i.max_worlds, i.heartbeat_at, \
        (select count(*) from mcrealm_world_leases l where l.server_id = i.server_id and l.expires_at > ?) \
        as loaded_worlds from mcrealm_instances i")
    .bind(now)
}

/// Every instance by name.
pub async fn list(db: &Db, now: Timestamp) -> Result<Vec<Instance>, Error> {
    db.fetch_all(instances(now).push(" order by i.name")).await
}

/// A registered instance.
pub async fn find(db: &Db, server_id: &str, now: Timestamp) -> Result<Instance, Error> {
    db.fetch_one(instances(now).push(" where i.server_id = ?").bind(server_id)).await
}

/// Creates or changes an instance. This counts as a heartbeat.
pub async fn register(db: &Db, server_id: &str, new: &Registration, now: Timestamp) -> Result<Instance, Error> {
    let row = insert("mcrealm_instances")
        .set("server_id", server_id)
        .set("name", &new.name)
        .set("host", &new.host)
        .set("port", new.port)
        .set("max_worlds", new.max_worlds)
        .set("heartbeat_at", now)
        .set("created_at", now)
        .set("updated_at", now)
        .or_update(&["server_id"], &["name", "host", "port", "max_worlds", "heartbeat_at", "updated_at"]);
    let tx = db.begin().await?;
    tx.execute(row).await?;
    let instance = find(&tx, server_id, now).await?;
    tx.commit().await?;
    Ok(instance)
}

/// Answers false for an instance that is not registered.
pub async fn beat(db: &Db, server_id: &str, now: Timestamp) -> Result<bool, Error> {
    let beat = update("mcrealm_instances", sql("server_id = ?").bind(server_id)).set("heartbeat_at", now);
    Ok(db.execute(beat).await? > 0)
}

/// Removes an instance with its leases and tickets. Answers false when there was none.
pub async fn deregister(db: &Db, server_id: &str) -> Result<bool, Error> {
    let tx = db.begin().await?;
    let removed = tx.execute(sql("delete from mcrealm_instances where server_id = ?").bind(server_id)).await? > 0;
    // MySQL 8 ignores the references that would do this.
    tx.execute(sql("delete from mcrealm_world_leases where server_id = ?").bind(server_id)).await?;
    tx.execute(sql("delete from mcrealm_transfer_tickets where target_server_id = ?").bind(server_id)).await?;
    tx.commit().await?;
    Ok(removed)
}

/// Makes others that need this instance wait for the end of the transaction. Answers false
/// when it is not registered.
pub async fn lock(tx: &Db, server_id: &str) -> Result<bool, Error> {
    lock_where(tx, sql("server_id = ?").bind(server_id)).await
}

/// The same for an instance that has to run, not only to be registered.
pub async fn lock_running(tx: &Db, server_id: &str, now: Timestamp) -> Result<bool, Error> {
    lock_where(tx, sql("server_id = ? and heartbeat_at > ?").bind(server_id).bind(stale_since(now))).await
}

async fn lock_where(tx: &Db, instance: Sql) -> Result<bool, Error> {
    Ok(tx.execute(update("mcrealm_instances", instance).set_to("updated_at", sql("updated_at"))).await? > 0)
}
