//! Every statement of the MCPass family.

use serde::Deserialize;

use crate::db::{Db, Error, Sql, Update, insert, sql, update};
use crate::modules::central::http::AccountKey;
use crate::util::clock::Timestamp;

/// The most a Java `int` and an `integer` column hold.
pub const MAX_INT: i64 = i32::MAX as i64;

/// One pass of one account.
pub struct PassKey {
    pub owner: AccountKey,
    pub pass_id: String,
}

#[derive(Debug, Deserialize)]
pub struct PassRecord {
    pub id: i64,
    pub account_type: String,
    pub account_uuid: String,
    pub mcpass_id: String,
    pub is_active: bool,
    pub points: i64,
    pub level: i64,
    pub ends_at: Option<Timestamp>,
}

#[derive(Debug, Deserialize)]
pub struct DefinitionRecord {
    pub id: String,
    pub head_texture: String,
    pub currency: String,
    pub level_cost: i64,
    pub max_level: i64,
    pub name: String,
}

/// What a pass sells its levels for.
pub struct LevelPrice {
    pub currency: String,
    pub level_cost: i64,
    pub max_level: i64,
}

const PASS: &str = "select id, account_type, account_uuid, mcpass_id, is_active, points, level, ends_at \
    from mcpass_passes where account_type = ? and account_uuid = ?";
const DEFINITION: &str = "select id, head_texture, currency, level_cost, max_level, name from mcpass_definitions";

fn passes_of(owner: &AccountKey) -> Sql {
    sql(PASS).bind(&owner.account_type).bind(&owner.account_uuid)
}

/// The condition that finds one pass.
fn is_pass(pass: &PassKey) -> Sql {
    let owner = &pass.owner;
    let condition = sql("account_type = ? and account_uuid = ? and mcpass_id = ?");
    condition.bind(&owner.account_type).bind(&owner.account_uuid).bind(&pass.pass_id)
}

fn change(condition: Sql, at: Timestamp) -> Update {
    update("mcpass_passes", condition).set("updated_at", at)
}

/// Gives an account a pass, and leaves one it already has alone.
pub async fn insert_pass(db: &Db, pass: &PassKey, at: Timestamp) -> Result<(), Error> {
    let row = insert("mcpass_passes")
        .set("account_type", &pass.owner.account_type)
        .set("account_uuid", &pass.owner.account_uuid)
        .set("mcpass_id", &pass.pass_id)
        .set("created_at", at)
        .set("updated_at", at)
        .or_ignore(&["account_type", "account_uuid", "mcpass_id"]);
    db.execute(row).await.map(drop)
}

pub async fn list_passes(db: &Db, owner: &AccountKey) -> Result<Vec<PassRecord>, Error> {
    db.fetch_all(passes_of(owner).push(" order by id")).await
}

pub async fn find_pass(db: &Db, pass: &PassKey) -> Result<Option<PassRecord>, Error> {
    db.fetch_optional(passes_of(&pass.owner).push(" and mcpass_id = ?").bind(&pass.pass_id)).await
}

pub async fn find_active_pass(db: &Db, owner: &AccountKey) -> Result<Option<PassRecord>, Error> {
    db.fetch_optional(passes_of(owner).push(" and is_active = ?").bind(true)).await
}

/// Makes one pass the active one and every other inactive. One statement that writes every
/// pass, so of two at the same time the later one wins and never both.
pub async fn activate(db: &Db, pass: &PassKey, at: Timestamp) -> Result<(), Error> {
    let owner = &pass.owner;
    let all = sql("account_type = ? and account_uuid = ?").bind(&owner.account_type).bind(&owner.account_uuid);
    db.execute(change(all, at).set_to("is_active", sql("(mcpass_id = ?)").bind(&pass.pass_id))).await.map(drop)
}

pub async fn deactivate(db: &Db, owner: &AccountKey, at: Timestamp) -> Result<(), Error> {
    let active = sql("account_type = ? and account_uuid = ? and is_active = ?");
    let active = active.bind(&owner.account_type).bind(&owner.account_uuid).bind(true);
    db.execute(change(active, at).set("is_active", false)).await.map(drop)
}

/// Adds to the points, which stay between zero and what the column holds. Answers how many
/// passes there were, as every change of a pass below does.
pub async fn add_points(db: &Db, pass: &PassKey, amount: i64, at: Timestamp) -> Result<u64, Error> {
    let sum = sql("case when points + ? < 0 then 0 when points + ? > ? then ? else points + ? end");
    let sum = sum.bind(amount).bind(amount).bind(MAX_INT).bind(MAX_INT).bind(amount);
    db.execute(change(is_pass(pass), at).set_to("points", sum)).await
}

pub async fn set_points(db: &Db, pass: &PassKey, points: i64, at: Timestamp) -> Result<u64, Error> {
    db.execute(change(is_pass(pass), at).set("points", points)).await
}

pub async fn set_end(db: &Db, pass: &PassKey, ends_at: Option<Timestamp>, at: Timestamp) -> Result<u64, Error> {
    db.execute(change(is_pass(pass), at).set("ends_at", ends_at)).await
}

/// Moves a pass to a level only from the expected one.
pub async fn move_level(db: &Db, pass: &PassKey, expected: i64, level: i64, at: Timestamp) -> Result<u64, Error> {
    let condition = is_pass(pass).push(" and level = ?").bind(expected);
    db.execute(change(condition, at).set("level", level)).await
}

pub async fn save_definition(db: &Db, id: &str, head_texture: &str, at: Timestamp) -> Result<(), Error> {
    let row = insert("mcpass_definitions")
        .set("id", id)
        .set("head_texture", head_texture)
        .set("created_at", at)
        .set("updated_at", at)
        .or_update(&["id"], &["head_texture", "updated_at"]);
    db.execute(row).await.map(drop)
}

pub async fn list_definitions(db: &Db) -> Result<Vec<DefinitionRecord>, Error> {
    db.fetch_all(sql(DEFINITION).push(" order by id")).await
}

pub async fn find_definition(db: &Db, id: &str) -> Result<Option<DefinitionRecord>, Error> {
    db.fetch_optional(sql(DEFINITION).push(" where id = ?").bind(id)).await
}

/// Answers how many definitions there were.
pub async fn set_price(db: &Db, id: &str, price: LevelPrice, at: Timestamp) -> Result<u64, Error> {
    let change = update("mcpass_definitions", sql("id = ?").bind(id))
        .set("currency", price.currency)
        .set("level_cost", price.level_cost)
        .set("max_level", price.max_level)
        .set("updated_at", at);
    db.execute(change).await
}

/// Changes the display name. Answers how many definitions there were.
pub async fn rename(db: &Db, id: &str, name: &str, at: Timestamp) -> Result<u64, Error> {
    let change = update("mcpass_definitions", sql("id = ?").bind(id)).set("name", name).set("updated_at", at);
    db.execute(change).await
}

pub async fn save_items(db: &Db, id: &str, page: i64, contents: &str, at: Timestamp) -> Result<(), Error> {
    let row = insert("mcpass_items")
        .set("pass_id", id)
        .set("page_index", page)
        .set("contents", contents)
        .set("created_at", at)
        .set("updated_at", at)
        .or_update(&["pass_id", "page_index"], &["contents", "updated_at"]);
    db.execute(row).await.map(drop)
}

pub async fn find_items(db: &Db, id: &str, page: i64) -> Result<Option<String>, Error> {
    #[derive(Deserialize)]
    struct Page {
        contents: String,
    }
    let query = sql("select contents from mcpass_items where pass_id = ? and page_index = ?").bind(id).bind(page);
    Ok(db.fetch_optional::<Page>(query).await?.map(|page| page.contents))
}

/// The number of the last page, or 0 without one.
pub async fn last_page(db: &Db, id: &str) -> Result<i64, Error> {
    #[derive(Deserialize)]
    struct Last {
        page: i64,
    }
    let query = sql("select coalesce(max(page_index), 0) as page from mcpass_items where pass_id = ?").bind(id);
    Ok(db.fetch_one::<Last>(query).await?.page)
}
