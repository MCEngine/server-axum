//! Every statement about the knowledge pages an operator adds.

use serde::{Deserialize, Serialize};

use crate::db::{Db, Error, insert, sql};
use crate::util::clock::Timestamp;
use crate::util::vectors::{cosine, parse_vector, top_k};

pub struct NewPage {
    pub title: String,
    pub content: String,
    pub source: Option<String>,
}

#[derive(Deserialize, Serialize)]
pub struct Page {
    pub id: i64,
    pub title: String,
    pub content: String,
    pub source: Option<String>,
    pub created_at: Timestamp,
}

pub async fn add(db: &Db, new: NewPage, model: &str, embedding: &[f64], at: Timestamp) -> Result<Page, Error> {
    let embedding = serde_json::to_string(embedding).map_err(|error| Error::Encode(error.into()))?;
    let row = insert("mcagents_knowledge")
        .set("title", &new.title)
        .set("content", &new.content)
        .set("source", new.source.as_deref())
        .set("created_at", at);
    let tx = db.begin().await?;
    let id = tx.insert_serial(row).await?;
    let row = insert("mcagents_knowledge_embeddings")
        .set("knowledge_id", id)
        .set("model_name", model)
        .set("embedding", embedding);
    tx.execute(row).await?;
    tx.commit().await?;
    Ok(Page { id, title: new.title, content: new.content, source: new.source, created_at: at })
}

pub async fn newest(db: &Db, limit: i64) -> Result<Vec<Page>, Error> {
    let query = sql("select id, title, content, source, created_at from mcagents_knowledge order by id desc limit ?");
    db.fetch_all(query.bind(limit)).await
}

/// Whether there was such a page. Its embeddings go first, because MySQL 8 does not
/// cascade.
pub async fn remove(db: &Db, id: i64) -> Result<bool, Error> {
    let tx = db.begin().await?;
    tx.execute(sql("delete from mcagents_knowledge_embeddings where knowledge_id = ?").bind(id)).await?;
    let removed = tx.execute(sql("delete from mcagents_knowledge where id = ?").bind(id)).await?;
    tx.commit().await?;
    Ok(removed > 0)
}

/// The pages embedded with `model` that are closest to `query`, with their similarity.
///
/// shortcut: every page is read and compared here, use a vector index when an operator
/// writes more pages than fit in memory.
pub async fn search(db: &Db, model: &str, query: &[f64], limit: usize) -> Result<Vec<(Page, f64)>, Error> {
    #[derive(Deserialize)]
    struct Embedded {
        id: i64,
        title: String,
        content: String,
        source: Option<String>,
        created_at: Timestamp,
        embedding: String,
    }
    let rows: Vec<Embedded> = db
        .fetch_all(
            sql("select k.id, k.title, k.content, k.source, k.created_at, e.embedding \
                 from mcagents_knowledge_embeddings e join mcagents_knowledge k on k.id = e.knowledge_id \
                 where e.model_name = ?")
            .bind(model),
        )
        .await?;
    let page = |row: Embedded| Page {
        id: row.id,
        title: row.title,
        content: row.content,
        source: row.source,
        created_at: row.created_at,
    };
    let closest = top_k(rows, |row| cosine(query, &parse_vector(&row.embedding)), limit);
    Ok(closest.into_iter().map(|(row, similarity)| (page(row), similarity)).collect())
}
