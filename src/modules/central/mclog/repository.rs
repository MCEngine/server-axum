//! Every statement about the log and its embeddings.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::db::{Db, Error, insert, sql};
use crate::util::clock::Timestamp;
use crate::util::vectors::{cosine, parse_vector, top_k};

/// The most embeddings one search reads.
const SEARCHED: i64 = 5000;
/// How many of them are in memory at once. One is up to 60 KB of text.
const PAGE: i64 = 200;

#[derive(Deserialize, Serialize)]
pub struct LogEntry {
    pub id: i64,
    pub contents: String,
    pub created_at: Timestamp,
}

pub async fn add(db: &Db, contents: String, at: Timestamp) -> Result<LogEntry, Error> {
    let id = db.insert_serial(insert("mclog_logs").set("contents", &contents).set("created_at", at)).await?;
    Ok(LogEntry { id, contents, created_at: at })
}

pub async fn exists(db: &Db, id: i64) -> Result<bool, Error> {
    let found: Option<serde_json::Value> =
        db.fetch_optional(sql("select id from mclog_logs where id = ?").bind(id)).await?;
    Ok(found.is_some())
}

pub async fn save_embedding(db: &Db, log_id: i64, model: &str, embedding: &[f64]) -> Result<(), Error> {
    let embedding = serde_json::to_string(embedding).map_err(|error| Error::Encode(error.into()))?;
    let row = insert("mclog_embeddings")
        .set("log_id", log_id)
        .set("model_name", model)
        .set("embedding", embedding)
        .or_update(&["log_id", "model_name"], &["embedding"]);
    db.execute(row).await.map(drop)
}

pub async fn newest(db: &Db, limit: i64) -> Result<Vec<LogEntry>, Error> {
    db.fetch_all(sql("select id, contents, created_at from mclog_logs order by id desc limit ?").bind(limit)).await
}

/// The newest entries embedded with `model` that are closest to `query`, with their
/// similarity.
///
/// shortcut: compares the newest `SEARCHED` embeddings here, a page at a time, use a vector
/// index when older entries have to be found too.
pub async fn search(db: &Db, model: &str, query: &[f64], limit: usize) -> Result<Vec<(LogEntry, f64)>, Error> {
    #[derive(Deserialize)]
    struct Embedded {
        log_id: i64,
        embedding: String,
    }
    let mut closest: Vec<(i64, f64)> = Vec::new();
    let mut before = i64::from(i32::MAX);
    for _ in 0..SEARCHED / PAGE {
        let page = sql("select log_id, embedding from mclog_embeddings \
                        where model_name = ? and log_id < ? order by log_id desc limit ?");
        let page: Vec<Embedded> = db.fetch_all(page.bind(model).bind(before).bind(PAGE)).await?;
        let Some(last) = page.last() else { break };
        before = last.log_id;
        closest.extend(page.iter().map(|row| (row.log_id, cosine(query, &parse_vector(&row.embedding)))));
        closest = top_k(closest, |(_, similarity)| *similarity, limit).into_iter().map(|(row, _)| row).collect();
    }
    let ids = closest.iter().map(|(id, _)| *id);
    let entries = sql("select id, contents, created_at from mclog_logs where id in ").push_list(ids);
    let entries: Vec<LogEntry> = db.fetch_all(entries).await?;
    let mut entries: HashMap<i64, LogEntry> = entries.into_iter().map(|entry| (entry.id, entry)).collect();
    Ok(closest.into_iter().filter_map(|(id, similarity)| Some((entries.remove(&id)?, similarity))).collect())
}

/// Deletes the entries that are older than `before`, and answers how many there were.
pub async fn prune(db: &Db, before: Timestamp) -> Result<u64, Error> {
    let tx = db.begin().await?;
    // MySQL 8 does not cascade.
    let embeddings = "delete from mclog_embeddings where log_id in (select id from mclog_logs where created_at < ?)";
    tx.execute(sql(embeddings).bind(before)).await?;
    let deleted = tx.execute(sql("delete from mclog_logs where created_at < ?").bind(before)).await?;
    tx.commit().await?;
    Ok(deleted)
}

pub async fn count(db: &Db) -> Result<i64, Error> {
    #[derive(Deserialize)]
    struct Count {
        total: i64,
    }
    Ok(db.fetch_one::<Count>(sql("select count(*) as total from mclog_logs")).await?.total)
}
