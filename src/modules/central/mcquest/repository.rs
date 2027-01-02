//! Every statement of the MCQuest family.
//!
//! A claim of a place first writes the counter of its quest, so two claims of one quest
//! wait for each other on every database.

use serde::{Deserialize, Serialize};

use crate::db::{Db, Error, Tx, insert, is_unique_violation, sql};

#[derive(Debug, Deserialize, Serialize)]
pub struct Quest {
    pub id: String,
    pub definition: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Progress {
    pub quest_id: String,
    pub scope: String,
    pub period: String,
    pub status: String,
    #[serde(rename(serialize = "count"))]
    pub progress: i64,
    pub attempts: i64,
    pub successes: i64,
    pub deadline: i64,
    pub started_at: i64,
}

/// One clear of a quest. Nothing deletes it, also not the quest.
#[derive(Debug)]
pub struct Clear {
    pub quest_id: String,
    pub scope: String,
    pub period: String,
    pub started_at: i64,
    pub ended_at: i64,
}

pub async fn quests(db: &Db) -> Result<Vec<Quest>, Error> {
    db.fetch_all(sql("select quest_id as id, definition from mcquest_quests order by quest_id")).await
}

pub async fn save_quest(db: &Db, id: &str, definition: &str) -> Result<(), Error> {
    let tx = db.begin().await?;
    tx.execute(sql("delete from mcquest_quests where quest_id = ?").bind(id)).await?;
    tx.execute(insert("mcquest_quests").set("quest_id", id).set("definition", definition)).await?;
    tx.commit().await
}

/// Deletes a quest with its progress and places. False when there was none.
pub async fn delete_quest(db: &Db, id: &str) -> Result<bool, Error> {
    let tx = db.begin().await?;
    tx.execute(sql("delete from mcquest_progress where quest_id = ?").bind(id)).await?;
    tx.execute(sql("delete from mcquest_places where quest_id = ?").bind(id)).await?;
    tx.execute(sql("delete from mcquest_winners where quest_id = ?").bind(id)).await?;
    let found = tx.execute(sql("delete from mcquest_quests where quest_id = ?").bind(id)).await? > 0;
    tx.commit().await?;
    Ok(found)
}

pub async fn progress(db: &Db, player: &str) -> Result<Vec<Progress>, Error> {
    let query = sql("select quest_id, scope, period, status, progress, attempts, successes, deadline, started_at \
         from mcquest_progress where player = ?");
    db.fetch_all(query.bind(player)).await
}

pub async fn save_progress(db: &Db, player: &str, row: Progress) -> Result<(), Error> {
    let tx = db.begin().await?;
    let old = sql("delete from mcquest_progress where player = ? and quest_id = ? and scope = ?");
    tx.execute(old.bind(player).bind(&row.quest_id).bind(&row.scope)).await?;
    let new = insert("mcquest_progress")
        .set("player", player)
        .set("quest_id", row.quest_id)
        .set("scope", row.scope)
        .set("period", row.period)
        .set("status", row.status)
        .set("progress", row.progress)
        .set("attempts", row.attempts)
        .set("successes", row.successes)
        .set("deadline", row.deadline)
        .set("started_at", row.started_at);
    tx.execute(new).await?;
    tx.commit().await
}

pub async fn record_clear(db: &Db, player: &str, clear: Clear) -> Result<(), Error> {
    let row = insert("mcquest_clears")
        .set("player", player)
        .set("quest_id", clear.quest_id)
        .set("scope", clear.scope)
        .set("period", clear.period)
        .set("started_at", clear.started_at)
        .set("ended_at", clear.ended_at)
        // Two clears may fall in one millisecond.
        .set("id", uuid::Uuid::new_v4().to_string());
    db.execute(row).await?;
    Ok(())
}

/// Takes one of `max` places. A player who has one keeps it.
pub async fn claim_place(db: &Db, id: &str, scope: &str, player: &str, max: i64) -> Result<bool, Error> {
    // The counter row outside the transaction: a duplicate key would end it on PostgreSQL.
    if places(db, id, scope).await? == 0 {
        let counter = insert("mcquest_places").set("quest_id", id).set("scope", scope).set("taken", 0_i64);
        match db.execute(counter).await {
            Err(error) if !is_unique_violation(&error) => return Err(error),
            _ => {}
        }
    }
    let tx = db.begin().await?;
    let lock = sql("update mcquest_places set taken = taken where quest_id = ? and scope = ?");
    tx.execute(lock.bind(id).bind(scope)).await?;
    if is_winner(&tx, id, scope, player).await? {
        return Ok(true);
    }
    let take = sql("update mcquest_places set taken = taken + 1 where quest_id = ? and scope = ? and taken < ?");
    if tx.execute(take.bind(id).bind(scope).bind(max)).await? == 0 {
        return Ok(false);
    }
    tx.execute(insert("mcquest_winners").set("quest_id", id).set("scope", scope).set("player", player)).await?;
    tx.commit().await?;
    Ok(true)
}

#[derive(Deserialize)]
struct Number {
    rows_found: i64,
}

pub async fn places(db: &Db, id: &str, scope: &str) -> Result<i64, Error> {
    let query = sql("select count(*) as rows_found from mcquest_winners where quest_id = ? and scope = ?");
    Ok(db.fetch_one::<Number>(query.bind(id).bind(scope)).await?.rows_found)
}

async fn is_winner(tx: &Tx, id: &str, scope: &str, player: &str) -> Result<bool, Error> {
    let query =
        sql("select count(*) as rows_found from mcquest_winners where quest_id = ? and scope = ? and player = ?");
    Ok(tx.fetch_one::<Number>(query.bind(id).bind(scope).bind(player)).await?.rows_found > 0)
}
