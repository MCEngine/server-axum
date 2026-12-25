//! Every statement about professions.

use serde::{Deserialize, Serialize};

use crate::db::{Db, Error, insert, sql, update};
use crate::util::clock::Timestamp;

#[derive(Deserialize)]
pub struct Profession {
    pub system_code: String,
    pub display_name: String,
}

#[derive(Deserialize, Serialize)]
pub struct Progress {
    pub level: i64,
    pub exp: i64,
}

/// Registers a profession once. The plugin does so for all of them on every start, and
/// the first name stays.
pub async fn add(db: &Db, profession: Profession, at: Timestamp) -> Result<(), Error> {
    let row = insert("mcidentity_professions")
        .set("system_code", profession.system_code)
        .set("display_name", profession.display_name)
        .set("created_at", at)
        .or_ignore(&["system_code"]);
    db.execute(row).await.map(drop)
}

pub async fn list(db: &Db) -> Result<Vec<Profession>, Error> {
    db.fetch_all(sql("select system_code, display_name from mcidentity_professions order by system_code")).await
}

pub async fn exists(db: &Db, code: &str) -> Result<bool, Error> {
    let query = sql("select system_code, display_name from mcidentity_professions where system_code = ?").bind(code);
    Ok(db.fetch_optional::<Profession>(query).await?.is_some())
}

/// The code of the profession a player wears.
pub async fn worn(db: &Db, player: &str) -> Result<Option<String>, Error> {
    #[derive(Deserialize)]
    struct Worn {
        profession_code: String,
    }
    let query = sql("select profession_code from mcidentity_player_professions where player_uuid = ?").bind(player);
    Ok(db.fetch_optional::<Worn>(query).await?.map(|row| row.profession_code))
}

pub async fn wear(db: &Db, player: &str, code: &str, at: Timestamp) -> Result<(), Error> {
    let row = insert("mcidentity_player_professions")
        .set("player_uuid", player)
        .set("profession_code", code)
        .set("equipped_at", at)
        .or_update(&["player_uuid"], &["profession_code", "equipped_at"]);
    db.execute(row).await.map(drop)
}

pub async fn progress(db: &Db, player: &str, code: &str) -> Result<Option<Progress>, Error> {
    let query = sql("select level, exp from mcidentity_player_profession_progress \
                     where player_uuid = ? and profession_code = ?");
    db.fetch_optional(query.bind(player).bind(code)).await
}

pub async fn save_progress(db: &Db, player: &str, code: &str, progress: Progress, at: Timestamp) -> Result<(), Error> {
    let row = insert("mcidentity_player_profession_progress")
        .set("player_uuid", player)
        .set("profession_code", code)
        .set("level", progress.level)
        .set("exp", progress.exp)
        .set("updated_at", at)
        .or_update(&["player_uuid", "profession_code"], &["level", "exp", "updated_at"]);
    db.execute(row).await.map(drop)
}

/// Writes the progress only over the `expected` one, and says whether it did.
pub async fn replace_progress(
    db: &Db,
    player: &str,
    code: &str,
    expected: &Progress,
    progress: Progress,
    at: Timestamp,
) -> Result<bool, Error> {
    let row = sql("player_uuid = ? and profession_code = ? and level = ? and exp = ?");
    let row = row.bind(player).bind(code).bind(expected.level).bind(expected.exp);
    let change = update("mcidentity_player_profession_progress", row)
        .set("level", progress.level)
        .set("exp", progress.exp)
        .set("updated_at", at);
    Ok(db.execute(change).await? > 0)
}

pub async fn log(db: &Db, player: &str, code: &str, action: &str, at: Timestamp) -> Result<(), Error> {
    let row = insert("mcidentity_profession_logs")
        .set("player_uuid", player)
        .set("profession_code", code)
        .set("action_type", action)
        .set("created_at", at);
    db.execute(row).await.map(drop)
}
