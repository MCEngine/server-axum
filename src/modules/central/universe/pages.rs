//! Inventory pages, ender chest pages and equipment, in the tables of one plugin.

use serde::{Deserialize, Serialize};

use super::accounts::ensure_account;
use super::parcels::{NewParcel, ParcelTable};
use super::sessions;
use crate::db::{Db, Error, Insert, Sql, insert, sql};
use crate::error::Error as ApiError;
use crate::modules::central::http::AccountKey;
use crate::util::clock::Timestamp;

/// The tables of one plugin, and the unique keys of their rows.
pub struct PageTables {
    pub inventory: &'static str,
    pub enderchest: &'static str,
    pub page_key: &'static [&'static str],
    pub equipment: &'static str,
    pub equipment_key: &'static [&'static str],
    pub parcels: ParcelTable,
}

impl PageTables {
    /// Deletes the pages, equipment, page limits, membership and name of an account, for
    /// MCRealm in every realm, and ends the session of the server that asks. The row of the
    /// account stays, because other tables point at it. Answers 409 to a server that does
    /// not hold the session. The parcels in the request are sent in the same transaction, and
    /// parcels the account did not get yet go to its heir.
    pub async fn delete_account(
        &self,
        db: &Db,
        key: &AccountKey,
        deletion: &Deletion,
        at: Timestamp,
    ) -> Result<(), ApiError> {
        let tx = db.begin().await?;
        ensure_account(&tx, key, at).await?;
        if !sessions::release(&tx, key, &deletion.server_id).await? {
            return Err(sessions::session_lost());
        }
        let shared = ["universe_account_property", "universe_account_membership", "universe_account_names"];
        for table in [self.inventory, self.enderchest, self.equipment].into_iter().chain(shared) {
            let rows = sql(format!("delete from {table} where account_type = ? and account_uuid = ?"));
            tx.execute(rows.bind(&key.account_type).bind(&key.account_uuid)).await?;
        }
        self.parcels.inherit(&tx, key, deletion.heir.as_ref(), at).await?;
        self.parcels.send(&tx, &deletion.sent, &deletion.server_id, at).await?;
        Ok(tx.commit().await?)
    }
}

/// What a server deletes an account with.
pub struct Deletion {
    pub server_id: String,
    pub heir: Option<AccountKey>,
    pub sent: Vec<NewParcel>,
}

#[derive(Clone, Copy)]
pub enum PageKind {
    Inventory,
    Enderchest,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Page {
    pub page_number: i64,
    /// Items in Base64.
    pub contents: String,
    pub updated_at: Timestamp,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Equipment {
    pub contents: String,
    pub updated_at: Timestamp,
}

pub struct NewPage {
    pub page_number: i64,
    pub contents: String,
}

/// What a server saves of an account at once: all of it when a player leaves.
#[derive(Default)]
pub struct Snapshot {
    pub inventory: Vec<NewPage>,
    pub equipment: Option<String>,
    pub enderchest: Vec<NewPage>,
    /// Items that leave the account with this save.
    pub sent: Vec<NewParcel>,
    /// The parcels whose items are in the pages of this save.
    pub received: Vec<String>,
}

/// Who saves: only the server that holds the session lock of the account may.
pub struct SessionClaim {
    pub server_id: String,
    /// Whether the lock ends with this save.
    pub is_released: bool,
}

/// The pages of one plugin, for MCRealm those of one realm.
pub struct PageStore {
    pub tables: &'static PageTables,
    pub realm_id: Option<String>,
}

impl PageStore {
    pub async fn list(&self, db: &Db, kind: PageKind, key: &AccountKey) -> Result<Vec<Page>, Error> {
        db.fetch_all(self.pages(kind, key).push(" order by page_number")).await
    }

    pub async fn page(&self, db: &Db, kind: PageKind, key: &AccountKey, number: i64) -> Result<Option<Page>, Error> {
        db.fetch_optional(self.pages(kind, key).push(" and page_number = ?").bind(number)).await
    }

    pub async fn equipment(&self, db: &Db, key: &AccountKey) -> Result<Option<Equipment>, Error> {
        let equipment = format!("select contents, updated_at from {}", self.tables.equipment);
        db.fetch_optional(self.of_account(equipment, key)).await
    }

    /// Writes everything in the snapshot, or nothing of it. Answers 409 to a server that
    /// lost the session, whose items are older than the stored ones.
    pub async fn save(
        &self,
        db: &Db,
        key: &AccountKey,
        snapshot: &Snapshot,
        session: &SessionClaim,
        at: Timestamp,
    ) -> Result<(), ApiError> {
        let tx = db.begin().await?;
        // Holds the row of the account, so nobody takes the session until this is written.
        ensure_account(&tx, key, at).await?;
        let is_held = if session.is_released {
            sessions::release(&tx, key, &session.server_id).await?
        } else {
            sessions::renew(&tx, key, &session.server_id, at).await?.is_some()
        };
        if !is_held {
            return Err(sessions::session_lost());
        }
        for (kind, pages) in [(PageKind::Inventory, &snapshot.inventory), (PageKind::Enderchest, &snapshot.enderchest)]
        {
            for page in pages {
                let row = self.row(self.table(kind), key, &page.contents, at).set("page_number", page.page_number);
                tx.execute(row.or_update(self.tables.page_key, &["contents", "updated_at"])).await?;
            }
        }
        if let Some(contents) = &snapshot.equipment {
            let row = self.row(self.tables.equipment, key, contents, at);
            tx.execute(row.or_update(self.tables.equipment_key, &["contents", "updated_at"])).await?;
        }
        self.tables.parcels.receive(&tx, key, &snapshot.received, at).await?;
        self.tables.parcels.send(&tx, &snapshot.sent, &session.server_id, at).await?;
        Ok(tx.commit().await?)
    }

    fn table(&self, kind: PageKind) -> &'static str {
        match kind {
            PageKind::Inventory => self.tables.inventory,
            PageKind::Enderchest => self.tables.enderchest,
        }
    }

    fn pages(&self, kind: PageKind, key: &AccountKey) -> Sql {
        self.of_account(format!("select page_number, contents, updated_at from {}", self.table(kind)), key)
    }

    fn of_account(&self, select: String, key: &AccountKey) -> Sql {
        sql(select)
            .push(" where account_type = ? and account_uuid = ?")
            .bind(&key.account_type)
            .bind(&key.account_uuid)
            .push_some(" and realm_id = ?", self.realm_id.as_deref())
    }

    fn row(&self, table: &'static str, key: &AccountKey, contents: &str, at: Timestamp) -> Insert {
        let row = insert(table)
            .set("account_type", &key.account_type)
            .set("account_uuid", &key.account_uuid)
            .set("contents", contents)
            .set("created_at", at)
            .set("updated_at", at);
        match &self.realm_id {
            Some(realm_id) => row.set("realm_id", realm_id),
            None => row,
        }
    }
}
