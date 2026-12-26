//! Which key speaks for which game server.

use serde::Deserialize;

use super::tables::ActivityTables;
use crate::db::{Db, insert, sql, update};
use crate::error::{Error, Result};
use crate::modules::central::keys::CentralCaller;
use crate::util::clock::Timestamp;

#[derive(Deserialize)]
struct Bound {
    key_id: String,
}

/// Refuses a server id that another issued key uses. The first key that names a server owns
/// it until that key is revoked. The master key may name every server.
pub async fn require_own(
    db: &Db,
    tables: &ActivityTables,
    caller: &CentralCaller,
    id: &str,
    at: Timestamp,
) -> Result<()> {
    if caller.id == "master" {
        return Ok(());
    }
    let bound = || sql(format!("select key_id from {} where server_id = ?", tables.server)).bind(id);
    if db.fetch_optional::<Bound>(bound()).await?.is_none() {
        let row = insert(tables.server).set("server_id", id).set("key_id", &caller.id).set("created_at", at.millis());
        db.execute(row.or_ignore(&["server_id"])).await?;
    }
    let owner = db.fetch_one::<Bound>(bound()).await?.key_id;
    if owner == caller.id {
        return Ok(());
    }
    let revoked =
        sql("server_id = ? and key_id in (select id from central_api_keys where revoked_at is not null)").bind(id);
    if db.execute(update(tables.server, revoked).set("key_id", &caller.id)).await? == 1 {
        return Ok(());
    }
    Err(Error::forbidden("server_not_yours", "Another key writes for this server."))
}
