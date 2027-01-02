//! Every statement about platforms and models.

use serde::{Deserialize, Serialize};

use crate::db::{self, Db, insert, sql};
use crate::error::{Error, Result};
use crate::util::clock::Timestamp;

#[derive(Deserialize, Serialize)]
pub struct Platform {
    id: i64,
    display_name: String,
    url: String,
    created_at: Timestamp,
    updated_at: Timestamp,
}

#[derive(Deserialize, Serialize)]
pub struct Model {
    platform_id: i64,
    model_id: String,
    created_at: Timestamp,
    updated_at: Timestamp,
}

const PLATFORM: &str = "select id, display_name, url, created_at, updated_at from mcagents_platforms";
const MODEL: &str = "select platform_id, model_id, created_at, updated_at from mcagents_models";

/// The platform of that name, created if it is new.
///
/// Every game server of a network asks for the same one on start, so the second gets the
/// row of the first. It is looked for before the insert, because an insert that finds a row
/// still uses up a number.
pub async fn ensure_platform(db: &Db, name: &str, url: &str, at: Timestamp) -> Result<Platform, db::Error> {
    let by_name = || sql(PLATFORM).push(" where display_name = ?").bind(name);
    if let Some(found) = db.fetch_optional(by_name()).await? {
        return Ok(found);
    }
    let row = insert("mcagents_platforms")
        .set("display_name", name)
        .set("url", url)
        .set("created_at", at)
        .set("updated_at", at)
        .or_ignore(&["display_name"]);
    db.execute(row).await?;
    db.fetch_one(by_name()).await
}

pub async fn platform(db: &Db, id: i64) -> Result<Option<Platform>, db::Error> {
    db.fetch_optional(sql(PLATFORM).push(" where id = ?").bind(id)).await
}

/// Refuses the number of a platform there is not.
pub async fn require_platform(db: &Db, id: i64) -> Result<()> {
    if platform(db, id).await?.is_some() {
        return Ok(());
    }
    Err(Error::not_found("platform_not_found", format!("No platform {id}.")))
}

pub async fn platforms(db: &Db) -> Result<Vec<Platform>, db::Error> {
    db.fetch_all(sql(PLATFORM).push(" order by id")).await
}

/// The model, registered if it is new.
pub async fn ensure_model(db: &Db, platform_id: i64, model_id: &str, at: Timestamp) -> Result<Model, db::Error> {
    let row = insert("mcagents_models")
        .set("platform_id", platform_id)
        .set("model_id", model_id)
        .set("created_at", at)
        .set("updated_at", at)
        .or_ignore(&["platform_id", "model_id"]);
    db.execute(row).await?;
    db.fetch_one(one_model(platform_id, model_id)).await
}

pub async fn model(db: &Db, platform_id: i64, model_id: &str) -> Result<Option<Model>, db::Error> {
    db.fetch_optional(one_model(platform_id, model_id)).await
}

fn one_model(platform_id: i64, model_id: &str) -> db::Sql {
    sql(MODEL).push(" where platform_id = ? and model_id = ?").bind(platform_id).bind(model_id)
}

pub async fn models(db: &Db, platform_id: i64) -> Result<Vec<Model>, db::Error> {
    db.fetch_all(sql(MODEL).push(" where platform_id = ? order by model_id").bind(platform_id)).await
}

/// Removes a model with the choices of it, unless a saved conversation names it. Answers whether it did.
pub async fn remove_model(db: &Db, platform_id: i64, model_id: &str) -> Result<bool, db::Error> {
    let named = |statement: &str| sql(statement).bind(platform_id).bind(model_id);
    let tx = db.begin().await?;
    let unused = named(
        "delete from mcagents_models where platform_id = ? and model_id = ? and not exists \
        (select 1 from mcagents_logs where platform_id = ? and model_id = ?)",
    );
    if tx.execute(unused.bind(platform_id).bind(model_id)).await? == 0 {
        return Ok(false);
    }
    tx.execute(named("delete from mcagents_sessions where platform_id = ? and model_id = ?")).await?;
    tx.commit().await?;
    Ok(true)
}
