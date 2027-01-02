//! The statements about the rewards of a pass: what they cost, who unlocked them and who did what.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::repository::PassKey;
use crate::db::{Db, Error, Insert, Merge, Sql, insert, sql, update};
use crate::util::clock::Timestamp;

/// When a pass can be played, in milliseconds since 1970, and what a reward costs by default.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Season {
    pub starts_at: Option<i64>,
    pub ends_at: Option<i64>,
    pub cost: String,
}

/// The place of a reward: its page and the slot on it.
#[derive(Clone, Copy, Debug)]
pub struct RewardPlace {
    pub page: i64,
    pub slot: i64,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct CostRecord {
    pub page: i64,
    pub slot: i64,
    pub cost: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct RewardRecord {
    pub page: i64,
    pub slot: i64,
    #[serde(rename(serialize = "collected"))]
    pub is_collected: bool,
}

/// Every table with rows of a pass. The definition itself is the last one.
const TABLES: [(&str, &str); 7] = [
    ("mcpass_progress", "pass_id"),
    ("mcpass_rewards", "pass_id"),
    ("mcpass_costs", "pass_id"),
    ("mcpass_seasons", "pass_id"),
    ("mcpass_items", "pass_id"),
    ("mcpass_passes", "mcpass_id"),
    ("mcpass_definitions", "id"),
];

/// Deletes a pass with everything about it, also from the accounts that own it. False when there was none.
pub async fn delete_pass(db: &Db, id: &str) -> Result<bool, Error> {
    let tx = db.begin().await?;
    let mut found = false;
    for (table, column) in TABLES {
        found = tx.execute(sql(format!("delete from {table} where {column} = ?")).bind(id)).await? > 0;
    }
    tx.commit().await?;
    Ok(found)
}

pub async fn save_season(db: &Db, id: &str, season: Season) -> Result<(), Error> {
    let row = insert("mcpass_seasons")
        .set("pass_id", id)
        .set("starts_at", season.starts_at)
        .set("ends_at", season.ends_at)
        .set("cost", season.cost)
        .or_update(&["pass_id"], &["starts_at", "ends_at", "cost"]);
    db.execute(row).await.map(drop)
}

pub async fn find_season(db: &Db, id: &str) -> Result<Option<Season>, Error> {
    db.fetch_optional(sql("select starts_at, ends_at, cost from mcpass_seasons where pass_id = ?").bind(id)).await
}

pub async fn save_cost(db: &Db, id: &str, place: RewardPlace, cost: &str) -> Result<(), Error> {
    let row = insert("mcpass_costs")
        .set("pass_id", id)
        .set("page_index", place.page)
        .set("slot", place.slot)
        .set("cost", cost)
        .or_update(&["pass_id", "page_index", "slot"], &["cost"]);
    db.execute(row).await.map(drop)
}

pub async fn delete_cost(db: &Db, id: &str, place: RewardPlace) -> Result<(), Error> {
    let old = sql("delete from mcpass_costs where pass_id = ? and page_index = ? and slot = ?");
    db.execute(old.bind(id).bind(place.page).bind(place.slot)).await.map(drop)
}

pub async fn list_costs(db: &Db, id: &str) -> Result<Vec<CostRecord>, Error> {
    let query =
        sql("select page_index as page, slot, cost from mcpass_costs where pass_id = ? order by page_index, slot");
    db.fetch_all(query.bind(id)).await
}

fn of_pass(statement: &str, pass: &PassKey) -> Sql {
    let owned = sql(format!("{statement} where account_type = ? and account_uuid = ? and pass_id = ?"));
    owned.bind(&pass.owner.account_type).bind(&pass.owner.account_uuid).bind(&pass.pass_id)
}

fn row_of(table: &'static str, pass: &PassKey) -> Insert {
    insert(table)
        .set("account_type", &pass.owner.account_type)
        .set("account_uuid", &pass.owner.account_uuid)
        .set("pass_id", &pass.pass_id)
}

/// Unlocks a reward. False when the account unlocked it before, so that nobody pays twice.
pub async fn claim(db: &Db, pass: &PassKey, place: RewardPlace, at: Timestamp) -> Result<bool, Error> {
    let row = row_of("mcpass_rewards", pass)
        .set("page_index", place.page)
        .set("slot", place.slot)
        .set("is_collected", false)
        .set("unlocked_at", at);
    db.insert_if_new(row).await
}

pub async fn release(db: &Db, pass: &PassKey, place: RewardPlace) -> Result<(), Error> {
    let old = of_pass("delete from mcpass_rewards", pass).push(" and page_index = ? and slot = ?");
    db.execute(old.bind(place.page).bind(place.slot)).await.map(drop)
}

/// Marks a reward as handed out or not. False when it was marked so already, or is not unlocked.
pub async fn collect(db: &Db, pass: &PassKey, place: RewardPlace, collected: bool) -> Result<bool, Error> {
    let owner = &pass.owner;
    let condition = sql("account_type = ? and account_uuid = ? and pass_id = ? and page_index = ? and slot = ? \
         and is_collected = ?")
    .bind(&owner.account_type)
    .bind(&owner.account_uuid)
    .bind(&pass.pass_id)
    .bind(place.page)
    .bind(place.slot)
    .bind(!collected);
    Ok(db.execute(update("mcpass_rewards", condition).set("is_collected", collected)).await? > 0)
}

pub async fn list_rewards(db: &Db, pass: &PassKey) -> Result<Vec<RewardRecord>, Error> {
    let read = "select page_index as page, slot, is_collected from mcpass_rewards";
    db.fetch_all(of_pass(read, pass).push(" order by page_index, slot")).await
}

/// Takes points only when there are enough.
pub async fn take_points(db: &Db, pass: &PassKey, points: i64, at: Timestamp) -> Result<bool, Error> {
    let owner = &pass.owner;
    let condition = sql("account_type = ? and account_uuid = ? and mcpass_id = ? and points >= ?")
        .bind(&owner.account_type)
        .bind(&owner.account_uuid)
        .bind(&pass.pass_id)
        .bind(points);
    let change =
        update("mcpass_passes", condition).set_to("points", sql("points - ?").bind(points)).set("updated_at", at);
    Ok(db.execute(change).await? > 0)
}

pub async fn add_progress(db: &Db, pass: &PassKey, amounts: &BTreeMap<String, i64>) -> Result<(), Error> {
    let tx = db.begin().await?;
    for (task, amount) in amounts {
        let row = row_of("mcpass_progress", pass).set("task", task).set("amount", *amount);
        let key = &["account_type", "account_uuid", "pass_id", "task"];
        tx.execute(row.or_merge(key, vec![("amount", Merge::Add)])).await?;
    }
    tx.commit().await
}

pub async fn progress(db: &Db, pass: &PassKey) -> Result<BTreeMap<String, i64>, Error> {
    #[derive(Deserialize)]
    struct Done {
        task: String,
        amount: i64,
    }
    let rows: Vec<Done> = db.fetch_all(of_pass("select task, amount from mcpass_progress", pass)).await?;
    Ok(rows.into_iter().map(|row| (row.task, row.amount)).collect())
}
