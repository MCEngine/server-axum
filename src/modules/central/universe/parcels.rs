//! Items on their way from one place to another, in the table of one plugin.
//!
//! What takes the items away writes the parcel in the same transaction, so a crash leaves
//! them either where they were or in the parcel. A finished parcel keeps its row without
//! its items for a while: a request that is sent again must not bring the items back.

use serde::{Deserialize, Serialize};

use super::world_guard::{WorldGuard, WorldWriter};
use crate::db::{Db, Error, insert, sql, update};
use crate::modules::central::http::AccountKey;
use crate::util::clock::Timestamp;

/// How long a finished parcel is remembered.
const FINISHED_DAYS: i64 = 30;

/// How many parcels one answer holds, because each has up to a page of items.
const MAX_ANSWER: i64 = 20;

pub struct ParcelTable {
    pub name: &'static str,
    /// Whether a parcel to an account belongs to one realm.
    pub has_realms: bool,
}

/// Where a parcel goes: to an account, or to a block of a world where the items fall.
pub enum Destination {
    Account { account: AccountKey, realm_id: Option<String> },
    Block { world_id: String, x: i64, y: i64, z: i64, is_dropped: bool },
}

pub struct NewParcel {
    pub id: String,
    pub destination: Destination,
    pub contents: String,
}

/// A parcel for an account.
#[derive(Debug, Serialize, Deserialize)]
pub struct AccountParcel {
    pub id: String,
    pub contents: String,
}

/// A parcel that falls to the ground.
#[derive(Debug, Serialize, Deserialize)]
pub struct BlockParcel {
    pub id: String,
    pub world_id: String,
    pub x: i64,
    pub y: i64,
    pub z: i64,
    pub contents: String,
}

/// A parcel that a server took and did not finish yet. Without its items.
#[derive(Debug, Serialize, Deserialize)]
pub struct ClaimedParcel {
    pub id: String,
    pub world_id: String,
    pub x: i64,
    pub y: i64,
    pub z: i64,
    pub claimed_by: String,
    pub claimed_at: Timestamp,
}

/// The server that drops parcels, and where it may.
pub struct Claim {
    pub guard: WorldGuard,
    /// What the guard of a world asks for, as with a chest.
    pub server_id: Option<String>,
    pub claimed_by: String,
    pub world_ids: Vec<String>,
    /// Parcels this server has already.
    pub known: Vec<String>,
}

impl ParcelTable {
    /// Stores parcels in the transaction that takes their items away. One that is stored
    /// already stays as it is. `sender` is the server that drops the parcels which are
    /// on the ground already.
    pub async fn send(&self, tx: &Db, parcels: &[NewParcel], sender: &str, at: Timestamp) -> Result<(), Error> {
        for parcel in parcels {
            let row = insert(self.name).set("id", &parcel.id).set("contents", &parcel.contents).set("created_at", at);
            let row = match &parcel.destination {
                Destination::Account { account, realm_id } => {
                    let row = row.set("account_type", &account.account_type).set("account_uuid", &account.account_uuid);
                    if self.has_realms { row.set("realm_id", realm_id.as_deref()) } else { row }
                }
                Destination::Block { world_id, x, y, z, is_dropped } => {
                    let row = row.set("world_id", world_id).set("x", *x).set("y", *y).set("z", *z);
                    if *is_dropped { row.set("claimed_by", sender).set("claimed_at", at) } else { row }
                }
            };
            tx.execute(row.or_ignore(&["id"])).await?;
        }
        Ok(())
    }

    /// The oldest parcels an account did not get yet, for MCRealm those of one realm.
    pub async fn of_account(
        &self,
        db: &Db,
        account: &AccountKey,
        realm_id: Option<&str>,
    ) -> Result<Vec<AccountParcel>, Error> {
        let parcels = sql(format!("select id, contents from {}", self.name))
            .push(" where account_type = ? and account_uuid = ? and finished_at is null")
            .bind(&account.account_type)
            .bind(&account.account_uuid)
            .push_some(" and realm_id = ?", realm_id)
            .push(" order by created_at, id limit ?")
            .bind(MAX_ANSWER);
        db.fetch_all(parcels).await
    }

    /// Finishes parcels in the transaction that stores their items with the account.
    pub async fn receive(&self, tx: &Db, account: &AccountKey, ids: &[String], at: Timestamp) -> Result<(), Error> {
        if ids.is_empty() {
            return Ok(());
        }
        let parcels = sql("account_type = ? and account_uuid = ? and finished_at is null and id in ")
            .bind(&account.account_type)
            .bind(&account.account_uuid)
            .push_list(ids);
        tx.execute(update(self.name, parcels).set("contents", "").set("finished_at", at)).await?;
        Ok(())
    }

    /// Gives the parcels of a deleted account to its heir, or finishes them.
    pub async fn inherit(
        &self,
        tx: &Db,
        account: &AccountKey,
        heir: Option<&AccountKey>,
        at: Timestamp,
    ) -> Result<(), Error> {
        let parcels = sql("account_type = ? and account_uuid = ? and finished_at is null")
            .bind(&account.account_type)
            .bind(&account.account_uuid);
        let change = update(self.name, parcels);
        tx.execute(match heir {
            Some(heir) => change.set("account_type", &heir.account_type).set("account_uuid", &heir.account_uuid),
            None => change.set("contents", "").set("finished_at", at),
        })
        .await?;
        Ok(())
    }

    /// Takes parcels for the worlds this server has, each for one server only. A parcel this
    /// server took before and does not know is answered again, because that answer was lost.
    pub async fn claim(&self, db: &Db, claim: Claim, at: Timestamp) -> Result<Vec<BlockParcel>, Error> {
        let waiting = sql(format!("select id, world_id, x, y, z, contents from {}", self.name))
            .push(" where finished_at is null and (claimed_by is null or claimed_by = ?)")
            .bind(&claim.claimed_by)
            .push(" and world_id in ")
            .push_list(&claim.world_ids);
        let waiting =
            if claim.known.is_empty() { waiting } else { waiting.push(" and id not in ").push_list(&claim.known) };
        let waiting = waiting.push(" order by world_id, created_at, id limit ?").bind(MAX_ANSWER);

        let tx = db.begin().await?;
        let mut parcels: Vec<BlockParcel> = tx.fetch_all(waiting).await?;
        let writer = WorldWriter { guard: claim.guard, server_id: claim.server_id };
        let mut world_ids: Vec<String> = parcels.iter().map(|parcel| parcel.world_id.clone()).collect();
        world_ids.dedup();
        for world_id in world_ids {
            if !writer.has(&tx, &world_id, at).await? {
                parcels.retain(|parcel| parcel.world_id != world_id);
            }
        }
        let mut taken = Vec::new();
        for parcel in parcels {
            let free = sql("id = ? and finished_at is null and (claimed_by is null or claimed_by = ?)")
                .bind(&parcel.id)
                .bind(&claim.claimed_by);
            let change = update(self.name, free).set("claimed_by", &claim.claimed_by).set("claimed_at", at);
            if tx.execute(change).await? == 1 {
                taken.push(parcel);
            }
        }
        tx.commit().await?;
        Ok(taken)
    }

    /// Finishes parcels this server dropped, and forgets those that finished long ago.
    pub async fn finish(&self, db: &Db, claimed_by: &str, ids: &[String], at: Timestamp) -> Result<(), Error> {
        let mine = sql("claimed_by = ? and finished_at is null and id in ").bind(claimed_by).push_list(ids);
        db.execute(update(self.name, mine).set("contents", "").set("finished_at", at)).await?;
        let old = sql(format!("delete from {} where finished_at < ?", self.name)).bind(at.plus_days(-FINISHED_DAYS));
        db.execute(old).await?;
        Ok(())
    }

    /// The parcels some server took and did not finish.
    pub async fn claimed(&self, db: &Db) -> Result<Vec<ClaimedParcel>, Error> {
        let claimed = sql(format!("select id, world_id, x, y, z, claimed_by, claimed_at from {}", self.name))
            .push(" where claimed_by is not null and finished_at is null order by claimed_at, id limit 1000");
        db.fetch_all(claimed).await
    }
}
