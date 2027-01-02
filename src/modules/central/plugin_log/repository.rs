//! Every statement about the log. An entry has an id from where it happened, so a batch that
//! arrives twice changes nothing.

use std::collections::HashSet;

use serde::Deserialize;
use serde_json::Value;

use super::statistics;
use crate::db::{Db, Error, insert, sql};
use crate::util::clock::Timestamp;

/// Which key speaks for which game server.
pub const SERVERS: &str = "plugin_log_server";
/// The category whose entries are the audit log.
pub const AUDIT: &str = "audit";

pub struct NewEntry {
    pub id: String,
    pub plugin: String,
    pub plugin_version: String,
    pub event_type: String,
    pub category: String,
    pub severity: String,
    pub source: String,
    pub occurred_at: i64,
    pub player_id: Option<String>,
    pub actor_type: String,
    pub actor_id: Option<String>,
    pub actor_name: Option<String>,
    pub correlation_id: Option<String>,
    /// A JSON object of texts.
    pub attributes: String,
    /// The day it counts for, `2027-01-02` in the time zone of the owner.
    pub day: String,
    /// What it was about, such as a title; empty for nothing.
    pub subject: String,
    /// How much it was about, such as money. It is below zero for what was taken.
    pub amount: f64,
    /// Whether it happened, and was not only tried.
    pub is_done: bool,
}

#[derive(Deserialize)]
struct IdRow {
    id: String,
}

/// What one start of one server recorded.
pub struct Batch {
    pub server_id: String,
    pub instance_id: String,
    pub entries: Vec<NewEntry>,
}

pub async fn store(db: &Db, batch: &Batch, at: Timestamp) -> Result<(), Error> {
    let tx = db.begin().await?;
    let known = known(&tx, &batch.entries).await?;
    for entry in &batch.entries {
        let row = insert("plugin_log")
            .set("id", &entry.id)
            .set("plugin", &entry.plugin)
            .set("plugin_version", &entry.plugin_version)
            .set("is_audit", entry.category == AUDIT)
            .set("event_type", &entry.event_type)
            .set("category", &entry.category)
            .set("severity", &entry.severity)
            .set("source", &entry.source)
            .set("occurred_at", entry.occurred_at)
            .set("recorded_at", at.millis())
            .set("server_id", &batch.server_id)
            .set("instance_id", &batch.instance_id)
            .set("player_id", entry.player_id.as_deref())
            .set("actor_type", &entry.actor_type)
            .set("actor_id", entry.actor_id.as_deref())
            .set("actor_name", entry.actor_name.as_deref())
            .set("correlation_id", entry.correlation_id.as_deref())
            .set("attributes", &entry.attributes);
        tx.execute(row.or_ignore(&["id"])).await?;
    }
    statistics::add(&tx, batch.entries.iter().filter(|entry| !known.contains(&entry.id))).await?;
    tx.commit().await
}

/// The entries that are there already, which must not count twice.
async fn known(db: &Db, entries: &[NewEntry]) -> Result<HashSet<String>, Error> {
    let ids = entries.iter().map(|entry| entry.id.as_str());
    let rows: Vec<IdRow> = db.fetch_all(sql("select id from plugin_log where id in ").push_list(ids)).await?;
    Ok(rows.into_iter().map(|row| row.id).collect())
}

/// The last row of the page before.
pub struct Cursor {
    pub at: i64,
    pub id: String,
}

pub struct EntryQuery {
    pub plugin: Option<String>,
    pub is_audit: bool,
    pub from: i64,
    pub to: i64,
    pub event_type: Option<String>,
    /// Whoever did it or had it done to them.
    pub player_id: Option<String>,
    pub server_id: Option<String>,
    pub severities: Vec<&'static str>,
    pub before: Option<Cursor>,
    pub limit: i64,
}

/// The newest entries first.
pub async fn entries(db: &Db, query: EntryQuery) -> Result<Vec<Value>, Error> {
    // The bound moves to the cursor, or the database reads every page before this one again.
    let to = query.before.as_ref().map_or(query.to, |cursor| query.to.min(cursor.at.saturating_add(1)));
    let mut rows =
        sql("select id, plugin, plugin_version, event_type, category, severity, source, occurred_at, recorded_at, \
         server_id, instance_id, player_id, actor_type, actor_id, actor_name, correlation_id, attributes \
         from plugin_log where is_audit = ? and occurred_at >= ? and occurred_at < ?")
        .bind(query.is_audit)
        .bind(query.from)
        .bind(to)
        .push_some(" and plugin = ?", query.plugin)
        .push_some(" and event_type = ?", query.event_type)
        .push_some(" and server_id = ?", query.server_id);
    if let Some(player) = query.player_id {
        rows = rows.push(" and (player_id = ? or actor_id = ?)").bind(player.clone()).bind(player);
    }
    if !query.severities.is_empty() {
        rows = rows.push(" and severity in ").push_list(query.severities);
    }
    if let Some(before) = query.before {
        rows = rows
            .push(" and (occurred_at < ? or (occurred_at = ? and id < ?))")
            .bind(before.at)
            .bind(before.at)
            .bind(before.id);
    }
    let rows: Vec<Value> =
        db.fetch_all(rows.push(" order by occurred_at desc, id desc limit ?").bind(query.limit)).await?;
    rows.into_iter().map(with_attributes).collect()
}

/// The text of the column as the JSON it holds.
fn with_attributes(mut row: Value) -> Result<Value, Error> {
    let text = row["attributes"].as_str().unwrap_or("{}");
    row["attributes"] = serde_json::from_str(text).map_err(|error| Error::Decode(error.into()))?;
    Ok(row)
}

/// Deletes at most `limit` entries that are older than `before`, and answers how many there were.
pub async fn prune(db: &Db, is_audit: bool, before: i64, limit: i64) -> Result<u64, Error> {
    let old = sql("select id from plugin_log where is_audit = ? and occurred_at < ? order by occurred_at, id limit ?");
    let ids: Vec<IdRow> = db.fetch_all(old.bind(is_audit).bind(before).bind(limit)).await?;
    if ids.is_empty() {
        return Ok(0);
    }
    db.execute(sql("delete from plugin_log where id in ").push_list(ids.into_iter().map(|row| row.id))).await
}
