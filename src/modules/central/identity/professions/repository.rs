//! Every statement about professions.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::db::{Db, Error, Sql, insert, sql, update};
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

/// Whether death takes the profession off; none for an unknown profession.
pub async fn drop_on_death(db: &Db, code: &str) -> Result<Option<bool>, Error> {
    #[derive(Deserialize)]
    struct Row {
        is_dropped: bool,
    }
    // SQLite tells a flag from a number by an `is_` name only.
    let query = sql("select drop_on_death as is_dropped from mcidentity_professions where system_code = ?").bind(code);
    Ok(db.fetch_optional::<Row>(query).await?.map(|row| row.is_dropped))
}

pub async fn set_drop_on_death(db: &Db, code: &str, value: bool) -> Result<(), Error> {
    let change = update("mcidentity_professions", sql("system_code = ?").bind(code)).set("drop_on_death", value);
    db.execute(change).await.map(drop)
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

/// One time a player wore a profession.
#[derive(Deserialize)]
pub struct Wear {
    pub player_uuid: String,
    pub profession_code: String,
    pub worn_at: i64,
    pub worn_cause: String,
    pub removed_at: Option<i64>,
    pub removed_cause: Option<String>,
    pub replaced_by: Option<String>,
    pub played_seconds: i64,
}

/// How much a profession has been worn.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Total {
    pub profession_code: String,
    pub wearers: i64,
    pub times: i64,
    pub played_seconds: i64,
}

fn open(player: &str) -> Sql {
    sql("player_uuid = ? and removed_at is null").bind(player)
}

/// Ends the wear of another profession and starts one of this, and says whether anything changed.
pub async fn record(db: &Db, player: &str, code: Option<&str>, cause: &str, at: Timestamp) -> Result<bool, Error> {
    #[derive(Deserialize)]
    struct Open {
        profession_code: String,
    }
    let query = sql("select profession_code from mcidentity_profession_wears \
                     where player_uuid = ? and removed_at is null")
    .bind(player);
    let worn = db.fetch_optional::<Open>(query).await?.map(|row| row.profession_code);
    if worn.as_deref() == code {
        return Ok(false);
    }
    if worn.is_some() {
        let end = update("mcidentity_profession_wears", open(player))
            .set("removed_at", at.millis())
            .set("removed_cause", cause)
            .set("replaced_by", code.map(str::to_owned));
        db.execute(end).await?;
    }
    if let Some(code) = code {
        let row = insert("mcidentity_profession_wears")
            .set("player_uuid", player)
            .set("profession_code", code)
            .set("worn_at", at.millis())
            .set("worn_cause", cause);
        db.execute(row).await?;
    }
    Ok(true)
}

pub async fn add_time(db: &Db, player: &str, seconds: i64) -> Result<(), Error> {
    let change = update("mcidentity_profession_wears", open(player))
        .set_to("played_seconds", sql("played_seconds + ?").bind(seconds));
    db.execute(change).await.map(drop)
}

/// Totals per profession, the most played first, of one player or of all.
// shortcut: added up here, because a sum has another type on every provider; move it into SQL
// when a server holds very many wears.
pub async fn totals(db: &Db, player: Option<&str>) -> Result<Vec<Total>, Error> {
    #[derive(Deserialize)]
    struct Row {
        profession_code: String,
        player_uuid: String,
        played_seconds: i64,
    }
    let mut query = sql("select profession_code, player_uuid, played_seconds from mcidentity_profession_wears");
    if let Some(player) = player {
        query = query.push(" where player_uuid = ?").bind(player);
    }
    let mut sums: BTreeMap<String, (HashSet<String>, i64, i64)> = BTreeMap::new();
    for row in db.fetch_all::<Row>(query).await? {
        let (wearers, times, seconds) = sums.entry(row.profession_code).or_default();
        wearers.insert(row.player_uuid);
        *times += 1;
        *seconds += row.played_seconds;
    }
    let mut totals: Vec<Total> = sums
        .into_iter()
        .map(|(profession_code, (wearers, times, played_seconds))| Total {
            profession_code,
            wearers: wearers.len() as i64,
            times,
            played_seconds,
        })
        .collect();
    totals.sort_by_key(|a| std::cmp::Reverse((a.played_seconds, a.times)));
    Ok(totals)
}

/// The newest wears of a profession.
pub async fn newest(db: &Db, code: &str, limit: i64) -> Result<Vec<Wear>, Error> {
    let query = sql("select player_uuid, profession_code, worn_at, worn_cause, removed_at, removed_cause, \
                     replaced_by, played_seconds from mcidentity_profession_wears \
                     where profession_code = ? order by worn_at desc, id desc limit ?");
    db.fetch_all(query.bind(code).bind(limit)).await
}
