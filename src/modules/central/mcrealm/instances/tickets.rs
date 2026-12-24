//! Transfer tickets: what lets a player arrive on another instance, once.

use serde::{Deserialize, Serialize};

use super::registry;
use crate::db::{Db, Error, insert, sql};
use crate::modules::central::http::AccountKey;
use crate::util::clock::Timestamp;
use crate::util::digest::sha256_hex;
use crate::util::ids::secret_token;

/// How long a player has to arrive.
const TICKET_TTL_MS: i64 = 30_000;

/// Who arrives, and for which world.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Transfer {
    #[serde(flatten)]
    pub account: AccountKey,
    pub world_id: String,
}

/// A new ticket. Only its hash is stored.
#[derive(Serialize)]
pub struct Ticket {
    ticket: String,
    expires_at: Timestamp,
}

/// Issues a ticket for an instance. Answers nothing when that is not registered.
pub async fn issue(
    db: &Db,
    transfer: &Transfer,
    target_server_id: &str,
    now: Timestamp,
) -> Result<Option<Ticket>, Error> {
    // On its own, because two that clean up in one transaction would wait for each other.
    db.execute(sql("delete from mcrealm_transfer_tickets where expires_at <= ?").bind(now)).await?;

    let new = Ticket { ticket: secret_token(), expires_at: now.plus_millis(TICKET_TTL_MS) };
    let row = insert("mcrealm_transfer_tickets")
        .set("ticket_hash", sha256_hex(&new.ticket))
        .set("account_type", &transfer.account.account_type)
        .set("account_uuid", &transfer.account.account_uuid)
        .set("world_id", &transfer.world_id)
        .set("target_server_id", target_server_id)
        .set("expires_at", new.expires_at)
        .set("created_at", now);
    let tx = db.begin().await?;
    if !registry::lock(&tx, target_server_id).await? {
        return Ok(None);
    }
    tx.execute(row).await?;
    tx.commit().await?;
    Ok(Some(new))
}

/// Redeems a ticket on the instance it is for. Answers nothing for one that is unknown,
/// used, expired or for another instance.
pub async fn consume(db: &Db, ticket: &str, server_id: &str, now: Timestamp) -> Result<Option<Transfer>, Error> {
    let hash = sha256_hex(ticket);
    let transfer = sql("select account_type, account_uuid, world_id from mcrealm_transfer_tickets")
        .push(" where ticket_hash = ? and target_server_id = ? and expires_at > ?")
        .bind(&hash)
        .bind(server_id)
        .bind(now);
    let transfer = db.fetch_optional(transfer).await?;
    // Of two requests with one ticket, only one deletes it.
    let used = sql("delete from mcrealm_transfer_tickets where ticket_hash = ? and target_server_id = ?")
        .bind(hash)
        .bind(server_id);
    Ok(if db.execute(used).await? > 0 { transfer } else { None })
}
