//! Reads what was recorded, in pages that start after the last row of the page before.

use serde::Deserialize;
use serde_json::Value;

use super::records::Place;
use super::tables::ActivityTables;
use crate::db::{Db, Error, Sql, sql};

/// No stay is longer, so a range has to look back no further. The plugins start a new stay then.
const MAX_STAY_MILLIS: i64 = 86_400_000;

/// A row of a page: its time and its id.
pub struct Cursor {
    pub at: i64,
    pub id: String,
}

/// One part of the network that a report is about.
pub struct Scope {
    pub kind: &'static str,
    pub id: String,
}

pub struct EventQuery {
    pub is_audit: bool,
    pub from: i64,
    pub to: i64,
    pub event_type: Option<String>,
    pub player_id: Option<String>,
    pub server_id: Option<String>,
    pub place: Place,
    pub before: Option<Cursor>,
    pub limit: i64,
}

pub async fn events(db: &Db, tables: &ActivityTables, query: EventQuery) -> Result<Vec<Value>, Error> {
    let realms = if tables.has_realms { "realm_id, universe_id, " } else { "" };
    let mut rows = sql(format!(
        "select id, event_type, event_version, category, severity, source, occurred_at, recorded_at, network_id, \
         plugin_version, server_id, instance_id, {realms}world_id, player_id, session_id, correlation_id, attributes, \
         schema_version from {} where occurred_at >= ? and occurred_at < ?",
        if query.is_audit { tables.audit } else { tables.event }
    ))
    .bind(query.from)
    .bind(page_to(query.to, &query.before))
    .push_some(" and event_type = ?", query.event_type)
    .push_some(" and player_id = ?", query.player_id)
    .push_some(" and server_id = ?", query.server_id)
    .push_some(" and world_id = ?", query.place.world_id);
    if tables.has_realms {
        rows = rows
            .push_some(" and realm_id = ?", query.place.realm_id)
            .push_some(" and universe_id = ?", query.place.universe_id);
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
    rows.into_iter().map(|row| with_json(row, "attributes")).collect()
}

/// The text of a column as the JSON it holds.
fn with_json(mut row: Value, column: &str) -> Result<Value, Error> {
    let text = row[column].as_str().unwrap_or("{}");
    row[column] = serde_json::from_str(text).map_err(|error| Error::Decode(error.into()))?;
    Ok(row)
}

pub struct StayQuery {
    pub from: i64,
    pub to: i64,
    pub player_id: Option<String>,
    pub scope: Option<Scope>,
    pub after: Option<Cursor>,
    pub limit: i64,
}

/// Where a page in rising order begins. Without this a database finds the first row of the page by reading every
/// page before it.
fn page_from(from: i64, after: &Option<Cursor>) -> i64 {
    after.as_ref().map_or(from, |cursor| from.max(cursor.at))
}

/// Where a page in falling order begins, for the same reason.
fn page_to(to: i64, before: &Option<Cursor>) -> i64 {
    before.as_ref().map_or(to, |cursor| to.min(cursor.at.saturating_add(1)))
}

fn after(rows: Sql, column: &str, cursor: Option<Cursor>) -> Sql {
    match cursor {
        None => rows,
        Some(cursor) => rows
            .push(&format!(" and ({column} > ? or ({column} = ? and id > ?))"))
            .bind(cursor.at)
            .bind(cursor.at)
            .bind(cursor.id),
    }
}

/// The stays of which some part lies in the range, by the time they began.
pub async fn stays(db: &Db, tables: &ActivityTables, query: StayQuery) -> Result<Vec<Value>, Error> {
    let realms = if tables.has_realms { "realm_id, universe_id, " } else { "" };
    let mut rows = sql(format!(
        "select id, session_id, player_id, server_id, instance_id, {realms}world_id, entered_at, seen_at, is_open, \
         end_reason, is_estimated from {} where entered_at >= ? and entered_at < ? and seen_at >= ?",
        tables.stay
    ))
    .bind(page_from(query.from.saturating_sub(MAX_STAY_MILLIS), &query.after))
    .bind(query.to)
    .bind(query.from)
    .push_some(" and player_id = ?", query.player_id);
    if let Some(Scope { kind, id }) = query.scope {
        let column = match kind {
            "server" => " and server_id = ?",
            "realm" => " and realm_id = ?",
            "universe" => " and universe_id = ?",
            "world" => " and world_id = ?",
            _ => "",
        };
        if !column.is_empty() {
            rows = rows.push(column).bind(id);
        }
    }
    db.fetch_all(after(rows, "entered_at", query.after).push(" order by entered_at, id limit ?").bind(query.limit))
        .await
}

pub struct SampleQuery {
    pub from: i64,
    pub to: i64,
    pub server_id: Option<String>,
    pub after: Option<Cursor>,
    pub limit: i64,
}

pub async fn samples(db: &Db, tables: &ActivityTables, query: SampleQuery) -> Result<Vec<Value>, Error> {
    let rows = sql(format!(
        "select id, server_id, instance_id, world_id, taken_at, metrics from {} where taken_at >= ? and taken_at < ?",
        tables.sample
    ))
    .bind(page_from(query.from, &query.after))
    .bind(query.to)
    .push_some(" and server_id = ?", query.server_id);
    let rows = after(rows, "taken_at", query.after).push(" order by taken_at, id limit ?").bind(query.limit);
    let rows: Vec<Value> = db.fetch_all(rows).await?;
    rows.into_iter().map(|row| with_json(row, "metrics")).collect()
}

/// How many players were in each scope for the first time in the range.
pub async fn new_players(db: &Db, tables: &ActivityTables, from: i64, to: i64) -> Result<Vec<Value>, Error> {
    let rows = sql(format!("select scope_kind, scope_id, count(*) as players from {}", tables.first))
        .push(" where first_at >= ? and first_at < ? group by scope_kind, scope_id")
        .bind(from)
        .bind(to);
    db.fetch_all(rows).await
}

#[derive(Deserialize)]
struct Player {
    player_id: String,
}

/// The players who were on the network for the first time in the range, by id.
pub async fn cohort(
    db: &Db,
    tables: &ActivityTables,
    from: i64,
    to: i64,
    after: Option<String>,
    limit: i64,
) -> Result<Vec<String>, Error> {
    let rows = sql(format!("select player_id from {} where scope_kind = 'network'", tables.first))
        .push(" and first_at >= ? and first_at < ?")
        .bind(from)
        .bind(to)
        .push_some(" and player_id > ?", after)
        .push(" order by player_id limit ?")
        .bind(limit);
    Ok(db.fetch_all::<Player>(rows).await?.into_iter().map(|row| row.player_id).collect())
}

pub async fn first_seen(db: &Db, tables: &ActivityTables, player_id: &str) -> Result<Option<i64>, Error> {
    #[derive(Deserialize)]
    struct First {
        first_at: i64,
    }
    let row = sql(format!("select first_at from {} where scope_kind = 'network' and scope_id = ''", tables.first))
        .push(" and player_id = ?")
        .bind(player_id);
    Ok(db.fetch_optional::<First>(row).await?.map(|row| row.first_at))
}
