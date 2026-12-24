//! Every statement of the news module.

use serde::Deserialize;

use crate::db::{Db, Error, insert, sql, update};
use crate::util::clock::Timestamp;

#[derive(Clone, Debug, Deserialize)]
pub struct NewsRecord {
    pub id: String,
    pub author_account_id: String,
    pub title: String,
    pub summary: String,
    /// Markdown, stored as typed.
    pub body: String,
    /// Since when it is out of view.
    pub hidden_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

pub struct NewNews {
    pub author_account_id: String,
    pub title: String,
    pub summary: String,
    pub body: String,
}

/// A change: nothing leaves a value alone, and `hidden_at: Some(None)` shows the item.
#[derive(Default)]
pub struct NewsPatch {
    pub title: Option<String>,
    pub summary: Option<String>,
    pub body: Option<String>,
    pub hidden_at: Option<Option<Timestamp>>,
}

const NEWS: &str = "select id, author_account_id, title, summary, body, hidden_at, created_at, updated_at from news";

pub async fn insert_news(db: &Db, id: &str, new: NewNews, at: Timestamp) -> Result<(), Error> {
    let row = insert("news")
        .set("id", id)
        .set("author_account_id", new.author_account_id)
        .set("title", new.title)
        .set("summary", new.summary)
        .set("body", new.body)
        .set("created_at", at)
        .set("updated_at", at);
    db.execute(row).await.map(drop)
}

pub async fn find(db: &Db, id: &str) -> Result<Option<NewsRecord>, Error> {
    db.fetch_optional(sql(NEWS).push(" where id = ?").bind(id)).await
}

/// The newest first. An id sorts by its time, so "after this one" needs no offset, and an
/// item published while somebody reads does not move the page.
pub async fn list(db: &Db, limit: i64, cursor: Option<&str>, include_hidden: bool) -> Result<Vec<NewsRecord>, Error> {
    let query = sql(NEWS)
        .push(if include_hidden { " where 1 = 1" } else { " where hidden_at is null" })
        .push_some(" and id < ?", cursor)
        .push(" order by id desc limit ?")
        .bind(limit);
    db.fetch_all(query).await
}

pub async fn change(db: &Db, id: &str, patch: NewsPatch, at: Timestamp) -> Result<(), Error> {
    let change = update("news", sql("id = ?").bind(id))
        .set_some("title", patch.title)
        .set_some("summary", patch.summary)
        .set_some("body", patch.body)
        .set_some("hidden_at", patch.hidden_at)
        .set("updated_at", at);
    db.execute(change).await.map(drop)
}

pub async fn delete(db: &Db, id: &str) -> Result<(), Error> {
    db.execute(sql("delete from news where id = ?").bind(id)).await.map(drop)
}
