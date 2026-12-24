//! Every statement about skills and runes, which differ only in their tables.

use serde::{Deserialize, Serialize};

use crate::db::{Db, Error, insert, sql};
use crate::util::clock::Timestamp;

#[derive(Clone, Copy)]
pub enum SlotKind {
    Skills,
    Runes,
}

impl SlotKind {
    fn catalogue_table(self) -> &'static str {
        match self {
            Self::Skills => "mcidentity_skills",
            Self::Runes => "mcidentity_runes",
        }
    }

    fn equipped_table(self) -> &'static str {
        match self {
            Self::Skills => "mcidentity_equipped_skills",
            Self::Runes => "mcidentity_equipped_runes",
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct CatalogueEntry {
    pub system_code: String,
    pub display_name: String,
    pub item: Option<String>,
}

#[derive(Deserialize)]
pub struct Equipped {
    pub slot: i64,
    pub item_code: String,
}

pub async fn save_entry(db: &Db, kind: SlotKind, entry: CatalogueEntry, at: Timestamp) -> Result<(), Error> {
    let row = insert(kind.catalogue_table())
        .set("system_code", entry.system_code)
        .set("display_name", entry.display_name)
        .set("item", entry.item)
        .set("created_at", at)
        .or_update(&["system_code"], &["display_name", "item"]);
    db.execute(row).await.map(drop)
}

pub async fn catalogue(db: &Db, kind: SlotKind) -> Result<Vec<CatalogueEntry>, Error> {
    let table = kind.catalogue_table();
    db.fetch_all(sql(format!("select system_code, display_name, item from {table} order by system_code"))).await
}

pub async fn equipped(db: &Db, kind: SlotKind, player: &str) -> Result<Vec<Equipped>, Error> {
    let table = kind.equipped_table();
    let query = sql(format!("select slot, item_code from {table} where player_uuid = ? order by slot"));
    db.fetch_all(query.bind(player)).await
}

pub async fn equip(db: &Db, kind: SlotKind, player: &str, slot: i64, item: &str, at: Timestamp) -> Result<(), Error> {
    let row = insert(kind.equipped_table())
        .set("player_uuid", player)
        .set("slot", slot)
        .set("item_code", item)
        .set("updated_at", at)
        .or_update(&["player_uuid", "slot"], &["item_code", "updated_at"]);
    db.execute(row).await.map(drop)
}

pub async fn clear(db: &Db, kind: SlotKind, player: &str, slot: i64) -> Result<(), Error> {
    let delete = sql(format!("delete from {} where player_uuid = ? and slot = ?", kind.equipped_table()));
    db.execute(delete.bind(player).bind(slot)).await.map(drop)
}
