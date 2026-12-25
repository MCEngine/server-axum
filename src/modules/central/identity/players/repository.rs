//! Every statement about the stats of a player.

use serde::{Deserialize, Serialize};

use crate::db::{Db, Error, insert, sql, update};
use crate::util::clock::Timestamp;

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

/// Whether the player was new. One that exists keeps its stats.
pub async fn create(db: &Db, player: &str, stats: &Stats, at: Timestamp) -> Result<bool, Error> {
    let row = insert("mcidentity_player_stats").set("player_uuid", player).set("updated_at", at);
    db.insert_if_new(stats.columns().into_iter().fold(row, |row, (column, value)| row.set(column, value))).await
}

pub async fn stats(db: &Db, player: &str) -> Result<Option<Stats>, Error> {
    let query = sql("select stat_points, energy, health, food, strength, defense, wisdom, luck, agility, resilience \
                     from mcidentity_player_stats where player_uuid = ?");
    db.fetch_optional(query.bind(player)).await
}

/// One of `STATS`.
pub async fn stat(db: &Db, player: &str, column: &'static str) -> Result<Option<i64>, Error> {
    #[derive(Deserialize)]
    struct Stat {
        amount: i64,
    }
    let query = sql(format!("select {column} as amount from mcidentity_player_stats where player_uuid = ?"));
    Ok(db.fetch_optional::<Stat>(query.bind(player)).await?.map(|row| row.amount))
}

/// Whether there is such a player.
pub async fn save(db: &Db, player: &str, stats: &Stats, at: Timestamp) -> Result<bool, Error> {
    let change = update("mcidentity_player_stats", sql("player_uuid = ?").bind(player)).set("updated_at", at);
    let change = stats.columns().into_iter().fold(change, |change, (column, value)| change.set(column, value));
    Ok(db.execute(change).await? > 0)
}

/// Adds in one statement, so two servers that add at once both count.
pub async fn add(db: &Db, player: &str, column: &'static str, amount: i64, at: Timestamp) -> Result<bool, Error> {
    let change = update("mcidentity_player_stats", sql("player_uuid = ?").bind(player))
        .set_to(column, sql(format!("{column} + ?")).bind(amount))
        .set("updated_at", at);
    Ok(db.execute(change).await? > 0)
}

/// Adds to several stats, all or none. Answers false when there is no such player, or one
/// of the stats that shrink would fall below zero.
pub async fn change(db: &Db, player: &str, changes: &[(&'static str, i64)], at: Timestamp) -> Result<bool, Error> {
    let mut allowed = sql("player_uuid = ?").bind(player);
    for (column, amount) in changes.iter().filter(|(_, amount)| *amount < 0) {
        allowed = allowed.push(&format!(" and {column} >= ?")).bind(-amount);
    }
    let change = update("mcidentity_player_stats", allowed).set("updated_at", at);
    let change = changes
        .iter()
        .fold(change, |change, (column, amount)| change.set_to(column, sql(format!("{column} + ?")).bind(*amount)));
    Ok(db.execute(change).await? > 0)
}
