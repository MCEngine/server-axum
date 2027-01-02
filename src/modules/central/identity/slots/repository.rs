//! Every statement about skills and runes, which differ only in their tables.

use serde::{Deserialize, Serialize};

use crate::db::{Db, Error, Insert, insert, sql, update};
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
    skill_code: Option<String>,
}

/// What a request puts into a slot. The item of one skill can have many texts, so a skill
/// also names its code, which a player has once.
pub struct Item {
    pub item_code: String,
    pub skill_code: Option<String>,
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

/// Deletes a rune from the catalogue and from every slot that holds it. The item of a rune is
/// its code.
pub async fn delete_entry(db: &Db, kind: SlotKind, code: &str) -> Result<bool, Error> {
    let tx = db.begin().await?;
    let equipped = sql(format!("delete from {} where item_code = ?", kind.equipped_table()));
    tx.execute(equipped.bind(code)).await?;
    let entry = sql(format!("delete from {} where system_code = ?", kind.catalogue_table()));
    let deleted = tx.execute(entry.bind(code)).await? > 0;
    tx.commit().await?;
    Ok(deleted)
}

pub async fn equipped(db: &Db, kind: SlotKind, player: &str) -> Result<Vec<Equipped>, Error> {
    let table = kind.equipped_table();
    // The item of a rune is its code.
    let code = match kind {
        SlotKind::Skills => "skill_code",
        SlotKind::Runes => "item_code as skill_code",
    };
    let query = sql(format!("select slot, item_code, {code} from {table} where player_uuid = ? order by slot"));
    db.fetch_all(query.bind(player)).await
}

fn slot_row(kind: SlotKind, player: &str, slot: i64, item: &Item, at: Timestamp) -> Insert {
    let row = insert(kind.equipped_table())
        .set("player_uuid", player)
        .set("slot", slot)
        .set("item_code", &item.item_code)
        .set("updated_at", at);
    match kind {
        SlotKind::Skills => row.set("skill_code", item.skill_code.as_ref()),
        SlotKind::Runes => row,
    }
}

/// Replaces what the slot holds with an item that has no code of its own.
pub async fn equip(db: &Db, kind: SlotKind, player: &str, slot: i64, item: &Item, at: Timestamp) -> Result<(), Error> {
    let columns: &[_] = match kind {
        SlotKind::Skills => &["item_code", "updated_at", "skill_code"],
        SlotKind::Runes => &["item_code", "updated_at"],
    };
    let row = slot_row(kind, player, slot, item, at);
    db.execute(row.or_update(&["player_uuid", "slot"], columns)).await.map(drop)
}

pub enum Filled {
    Yes,
    /// The slot holds something already.
    SlotTaken,
    /// The same item is in another slot.
    AlreadyEquipped,
}

/// Fills a slot with an item the player has in no other slot. With `expects_empty` it
/// replaces nothing.
pub async fn equip_once(
    db: &Db,
    kind: SlotKind,
    player: &str,
    slot: i64,
    item: &Item,
    expects_empty: bool,
    at: Timestamp,
) -> Result<Filled, Error> {
    let tx = db.begin().await?;
    // The plugin stores the stats of a player at the join, so requests for one player take
    // turns on that row.
    let stats = update("mcidentity_player_stats", sql("player_uuid = ?").bind(player));
    tx.execute(stats.set_to("updated_at", sql("updated_at"))).await?;
    if !expects_empty {
        clear(&tx, kind, player, slot).await?;
    }
    if let Some(refusal) = refusal(&tx, kind, player, slot, item).await? {
        return Ok(refusal);
    }
    // A player without stats has no row to take turns on, and the keys of the table decide.
    if !tx.insert_if_new(slot_row(kind, player, slot, item, at)).await? {
        drop(tx);
        return Ok(refusal(db, kind, player, slot, item).await?.unwrap_or(Filled::SlotTaken));
    }
    tx.commit().await?;
    Ok(Filled::Yes)
}

async fn refusal(db: &Db, kind: SlotKind, player: &str, slot: i64, item: &Item) -> Result<Option<Filled>, Error> {
    let equipped = equipped(db, kind, player).await?;
    if equipped.iter().any(|other| other.slot == slot) {
        return Ok(Some(Filled::SlotTaken));
    }
    let is_same = |other: &Equipped| {
        other.item_code == item.item_code || item.skill_code.is_some() && other.skill_code == item.skill_code
    };
    Ok(equipped.iter().any(is_same).then_some(Filled::AlreadyEquipped))
}

pub async fn clear(db: &Db, kind: SlotKind, player: &str, slot: i64) -> Result<(), Error> {
    let delete = sql(format!("delete from {} where player_uuid = ? and slot = ?", kind.equipped_table()));
    db.execute(delete.bind(player).bind(slot)).await.map(drop)
}
