//! Every statement about cosmetics.

use serde::{Deserialize, Serialize};

use crate::db::{Db, Error, insert, sql};
use crate::util::clock::Timestamp;

#[derive(Default, Deserialize, Serialize)]
pub struct Cosmetics {
    skin: Option<String>,
    aura: Option<String>,
}

pub async fn read(db: &Db, player: &str) -> Result<Option<Cosmetics>, Error> {
    db.fetch_optional(sql("select skin, aura from mcidentity_cosmetics where player_uuid = ?").bind(player)).await
}

/// Changes what is there: nothing leaves a value alone, and `Some(None)` clears it. One
/// statement, so the skin and the aura saved at once both stay.
pub async fn save(
    db: &Db,
    player: &str,
    skin: Option<Option<String>>,
    aura: Option<Option<String>>,
    at: Timestamp,
) -> Result<(), Error> {
    let mut changed = vec!["updated_at"];
    changed.extend(skin.is_some().then_some("skin"));
    changed.extend(aura.is_some().then_some("aura"));
    let row = insert("mcidentity_cosmetics")
        .set("player_uuid", player)
        .set("skin", skin.flatten())
        .set("aura", aura.flatten())
        .set("updated_at", at)
        .or_update(&["player_uuid"], &changed);
    db.execute(row).await.map(drop)
}
