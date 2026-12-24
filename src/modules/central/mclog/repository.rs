//! Every statement about the log and its embeddings.

use serde::{Deserialize, Serialize};

use crate::db::{Db, Error, insert, sql};
use crate::util::clock::Timestamp;
use crate::util::vectors::{cosine, parse_vector, top_k};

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

/// The entries embedded with `model` that are closest to `query`, with their similarity.
///
/// shortcut: every embedding of the model is read and compared here, use a vector index
/// when the log grows past what fits in memory.
pub async fn search(db: &Db, model: &str, query: &[f64], limit: usize) -> Result<Vec<(LogEntry, f64)>, Error> {
    #[derive(Deserialize)]
    struct Embedded {
        id: i64,
        contents: String,
        created_at: Timestamp,
        embedding: String,
    }
    let rows: Vec<Embedded> = db
        .fetch_all(
            sql("select l.id, l.contents, l.created_at, e.embedding from mclog_embeddings e \
                 join mclog_logs l on l.id = e.log_id where e.model_name = ?")
            .bind(model),
        )
        .await?;
    let closest = top_k(rows, |row| cosine(query, &parse_vector(&row.embedding)), limit);
    let entry = |row: Embedded| LogEntry { id: row.id, contents: row.contents, created_at: row.created_at };
    Ok(closest.into_iter().map(|(row, similarity)| (entry(row), similarity)).collect())
}

pub async fn count(db: &Db) -> Result<i64, Error> {
    #[derive(Deserialize)]
    struct Count {
        total: i64,
    }
    Ok(db.fetch_one::<Count>(sql("select count(*) as total from mclog_logs")).await?.total)
}
