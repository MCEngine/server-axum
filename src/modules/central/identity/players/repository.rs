//! Every statement about identity keys and their stats. A player's stats are those of the key they wear.

use serde::{Deserialize, Serialize};

use crate::db::{Db, Error, insert, is_unique_violation, sql, update};
use crate::util::clock::Timestamp;

const DROP_ON_DEATH: &str = "drop_on_death";

/// The nine stats one may read alone or add to. They are the names of the columns.
pub const STATS: [&str; 9] =
    ["energy", "health", "food", "strength", "defense", "wisdom", "luck", "agility", "resilience"];

#[derive(Deserialize, Serialize)]
pub struct Stats {
    #[serde(rename(serialize = "statPoints"))]
    pub stat_points: i64,
    pub energy: i64,
    pub health: i64,
    pub food: i64,
    pub strength: i64,
    pub defense: i64,
    pub wisdom: i64,
    pub luck: i64,
    pub agility: i64,
    pub resilience: i64,
}

impl Stats {
    fn columns(&self) -> [(&'static str, i64); 10] {
        [
            ("stat_points", self.stat_points),
            ("energy", self.energy),
            ("health", self.health),
            ("food", self.food),
            ("strength", self.strength),
            ("defense", self.defense),
            ("wisdom", self.wisdom),
            ("luck", self.luck),
            ("agility", self.agility),
            ("resilience", self.resilience),
        ]
    }
}

/// Whether the key was new. One that exists keeps its stats.
pub async fn create(db: &Db, key: &str, stats: &Stats, at: Timestamp) -> Result<bool, Error> {
    let row = insert("mcidentity_keys").set("key_uuid", key).set("updated_at", at);
    db.insert_if_new(stats.columns().into_iter().fold(row, |row, (column, value)| row.set(column, value))).await
}

pub async fn stats(db: &Db, player: &str) -> Result<Option<Stats>, Error> {
    let query = sql("select stat_points, energy, health, food, strength, defense, wisdom, luck, agility, resilience \
                     from mcidentity_keys where worn_by = ?");
    db.fetch_optional(query.bind(player)).await
}

/// One of `STATS`.
pub async fn stat(db: &Db, player: &str, column: &'static str) -> Result<Option<i64>, Error> {
    #[derive(Deserialize)]
    struct Stat {
        amount: i64,
    }
    let query = sql(format!("select {column} as amount from mcidentity_keys where worn_by = ?"));
    Ok(db.fetch_optional::<Stat>(query.bind(player)).await?.map(|row| row.amount))
}

/// Whether the player wears a key.
pub async fn save(db: &Db, player: &str, stats: &Stats, at: Timestamp) -> Result<bool, Error> {
    let change = update("mcidentity_keys", sql("worn_by = ?").bind(player)).set("updated_at", at);
    let change = stats.columns().into_iter().fold(change, |change, (column, value)| change.set(column, value));
    Ok(db.execute(change).await? > 0)
}

/// Adds in one statement, so two servers that add at once both count.
pub async fn add(db: &Db, player: &str, column: &'static str, amount: i64, at: Timestamp) -> Result<bool, Error> {
    let change = update("mcidentity_keys", sql("worn_by = ?").bind(player))
        .set_to(column, sql(format!("{column} + ?")).bind(amount))
        .set("updated_at", at);
    Ok(db.execute(change).await? > 0)
}

/// Adds to several stats, all or none. Answers false when the player wears no key, or one
/// of the stats that shrink would fall below zero.
pub async fn change(db: &Db, player: &str, changes: &[(&'static str, i64)], at: Timestamp) -> Result<bool, Error> {
    let mut allowed = sql("worn_by = ?").bind(player);
    for (column, amount) in changes.iter().filter(|(_, amount)| *amount < 0) {
        allowed = allowed.push(&format!(" and {column} >= ?")).bind(-amount);
    }
    let change = update("mcidentity_keys", allowed).set("updated_at", at);
    let change = changes
        .iter()
        .fold(change, |change, (column, amount)| change.set_to(column, sql(format!("{column} + ?")).bind(*amount)));
    Ok(db.execute(change).await? > 0)
}

pub async fn worn_key(db: &Db, player: &str) -> Result<Option<String>, Error> {
    #[derive(Deserialize)]
    struct Key {
        key_uuid: String,
    }
    let query = sql("select key_uuid from mcidentity_keys where worn_by = ?");
    Ok(db.fetch_optional::<Key>(query.bind(player)).await?.map(|row| row.key_uuid))
}

pub async fn key_exists(db: &Db, key: &str) -> Result<bool, Error> {
    #[derive(Deserialize)]
    struct Key {
        stat_points: i64,
    }
    let query = sql("select stat_points from mcidentity_keys where key_uuid = ?");
    Ok(db.fetch_optional::<Key>(query.bind(key)).await?.map(|row| row.stat_points).is_some())
}

/// False when someone wears the key, or the player already wears one: `worn_by` is unique.
pub async fn wear(db: &Db, player: &str, key: &str) -> Result<bool, Error> {
    let free = sql("key_uuid = ? and worn_by is null").bind(key);
    match db.execute(update("mcidentity_keys", free).set("worn_by", player)).await {
        Err(error) if is_unique_violation(&error) => Ok(false),
        changed => Ok(changed? > 0),
    }
}

/// Takes the key off only while this player still wears it.
pub async fn unwear(db: &Db, player: &str, key: &str) -> Result<bool, Error> {
    let worn = sql("key_uuid = ? and worn_by = ?").bind(key).bind(player);
    Ok(db.execute(update("mcidentity_keys", worn).set_to("worn_by", sql("null"))).await? > 0)
}

pub async fn drop_on_death(db: &Db) -> Result<bool, Error> {
    #[derive(Deserialize)]
    struct Switch {
        is_enabled: bool,
    }
    let query = sql("select is_enabled from mcidentity_options where name = ?").bind(DROP_ON_DEATH);
    Ok(db.fetch_optional::<Switch>(query).await?.is_some_and(|row| row.is_enabled))
}

pub async fn set_drop_on_death(db: &Db, enabled: bool) -> Result<(), Error> {
    let row = insert("mcidentity_options").set("name", DROP_ON_DEATH).set("is_enabled", enabled);
    if !db.insert_if_new(row).await? {
        let change = update("mcidentity_options", sql("name = ?").bind(DROP_ON_DEATH));
        db.execute(change.set("is_enabled", enabled)).await?;
    }
    Ok(())
}
