//! Every statement behind MCEconomySlayerRewards.

use serde::{Deserialize, Serialize};
use serde_json::Number;

use super::super::action::money;
use crate::db::{Db, Error, insert, sql};
use crate::util::clock::Timestamp;

const KEPT_DAYS: i64 = 90;

pub struct NewKill {
    pub player_uuid: String,
    pub mob_type: String,
    pub world: Option<String>,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// The coordinates stay as the database layer read them: `64`, not `64.0`.
#[derive(Deserialize, Serialize)]
pub struct Kill {
    player_uuid: String,
    mob_type: String,
    world: Option<String>,
    x: Number,
    y: Number,
    z: Number,
    created_at: Timestamp,
}

#[derive(Deserialize, Serialize)]
pub struct Reward {
    pub player_uuid: String,
    pub mob_type: String,
    pub currency: String,
    #[serde(serialize_with = "money")]
    pub amount: i64,
    pub created_at: Timestamp,
}

pub async fn log_kill(db: &Db, kill: NewKill, at: Timestamp) -> Result<(), Error> {
    forget_old(db, "slayerrewards_kills", &kill.player_uuid, at).await?;
    let row = insert("slayerrewards_kills")
        .set("player_uuid", kill.player_uuid)
        .set("mob_type", kill.mob_type)
        .set("world", kill.world)
        .set("x", kill.x)
        .set("y", kill.y)
        .set("z", kill.z)
        .set("created_at", at);
    db.execute(row).await.map(drop)
}

pub async fn log_reward(db: &Db, reward: Reward) -> Result<(), Error> {
    forget_old(db, "slayerrewards_rewards", &reward.player_uuid, reward.created_at).await?;
    let row = insert("slayerrewards_rewards")
        .set("player_uuid", reward.player_uuid)
        .set("mob_type", reward.mob_type)
        .set("currency", reward.currency)
        .set("amount", reward.amount)
        .set("created_at", reward.created_at);
    db.execute(row).await.map(drop)
}

/// Deletes the entries of a player that are older than `KEPT_DAYS`, so the table ends.
async fn forget_old(db: &Db, table: &str, player: &str, at: Timestamp) -> Result<(), Error> {
    let old = sql(format!("delete from {table} where player_uuid = ? and created_at < ?"));
    db.execute(old.bind(player).bind(at.plus_days(-KEPT_DAYS))).await.map(drop)
}

/// The newest kills of a player.
pub async fn kills(db: &Db, player: &str, limit: i64) -> Result<Vec<Kill>, Error> {
    let query = sql("select player_uuid, mob_type, world, x, y, z, created_at from slayerrewards_kills \
                     where player_uuid = ? order by id desc limit ?");
    db.fetch_all(query.bind(player).bind(limit)).await
}

/// The newest payouts of a player.
pub async fn rewards(db: &Db, player: &str, limit: i64) -> Result<Vec<Reward>, Error> {
    let query = sql("select player_uuid, mob_type, currency, amount, created_at from slayerrewards_rewards \
                     where player_uuid = ? order by id desc limit ?");
    db.fetch_all(query.bind(player).bind(limit)).await
}
