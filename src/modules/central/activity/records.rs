//! Stores a batch. Everything has an id, so a batch that arrives twice changes nothing.

use serde::Deserialize;

use super::tables::ActivityTables;
use crate::db::{Db, Error, insert, sql, update};
use crate::util::clock::Timestamp;

/// Where something happened. MCMultiverse has no realm and no universe.
#[derive(Clone, Debug, Default)]
pub struct Place {
    pub realm_id: Option<String>,
    pub universe_id: Option<String>,
    pub world_id: Option<String>,
}

pub struct NewEvent {
    pub id: String,
    pub event_type: String,
    pub event_version: i64,
    pub category: String,
    pub severity: String,
    pub source: String,
    pub occurred_at: i64,
    pub network_id: String,
    pub plugin_version: String,
    pub instance_id: String,
    pub place: Place,
    pub player_id: Option<String>,
    pub session_id: Option<String>,
    pub correlation_id: Option<String>,
    /// A JSON object of texts.
    pub attributes: String,
    pub schema_version: i64,
}

/// One player in one world of one server.
pub struct NewStay {
    pub id: String,
    pub session_id: String,
    pub player_id: String,
    pub instance_id: String,
    pub place: Place,
    pub entered_at: i64,
    pub seen_at: i64,
    pub is_open: bool,
    pub end_reason: Option<String>,
    pub is_estimated: bool,
}

pub struct NewSample {
    pub id: String,
    pub instance_id: String,
    pub world_id: Option<String>,
    pub taken_at: i64,
    /// A JSON object of numbers.
    pub metrics: String,
}

/// What one server recorded.
pub struct Batch {
    pub server_id: String,
    pub events: Vec<NewEvent>,
    pub stays: Vec<NewStay>,
    pub samples: Vec<NewSample>,
}

/// The category whose events are the audit log, with a table of its own.
pub const AUDIT: &str = "audit";

pub async fn store(db: &Db, tables: &ActivityTables, batch: &Batch, at: Timestamp) -> Result<(), Error> {
    let now = at.millis();
    let tx = db.begin().await?;
    for event in &batch.events {
        store_event(&tx, tables, &batch.server_id, event, now).await?;
    }
    for stay in &batch.stays {
        store_stay(&tx, tables, &batch.server_id, stay, now).await?;
    }
    for sample in &batch.samples {
        let row = insert(tables.sample)
            .set("id", &sample.id)
            .set("server_id", &batch.server_id)
            .set("instance_id", &sample.instance_id)
            .set("world_id", sample.world_id.as_deref())
            .set("taken_at", sample.taken_at)
            .set("metrics", &sample.metrics);
        tx.execute(row.or_ignore(&["id"])).await?;
    }
    tx.commit().await
}

async fn store_event(
    tx: &Db,
    tables: &ActivityTables,
    server_id: &str,
    event: &NewEvent,
    now: i64,
) -> Result<(), Error> {
    let row = insert(if event.category == AUDIT { tables.audit } else { tables.event })
        .set("id", &event.id)
        .set("event_type", &event.event_type)
        .set("event_version", event.event_version)
        .set("category", &event.category)
        .set("severity", &event.severity)
        .set("source", &event.source)
        .set("occurred_at", event.occurred_at)
        .set("recorded_at", now)
        .set("network_id", &event.network_id)
        .set("plugin_version", &event.plugin_version)
        .set("server_id", server_id)
        .set("instance_id", &event.instance_id)
        .set("world_id", event.place.world_id.as_deref())
        .set("player_id", event.player_id.as_deref())
        .set("session_id", event.session_id.as_deref())
        .set("correlation_id", event.correlation_id.as_deref())
        .set("attributes", &event.attributes)
        .set("schema_version", event.schema_version);
    let row = if tables.has_realms {
        row.set("realm_id", event.place.realm_id.as_deref()).set("universe_id", event.place.universe_id.as_deref())
    } else {
        row
    };
    tx.execute(row.or_ignore(&["id"])).await?;
    Ok(())
}

/// A stay is sent again while it goes on. An older state never replaces a newer one, and a
/// stay that was closed as lost goes on when its server turns out to be alive.
async fn store_stay(tx: &Db, tables: &ActivityTables, server_id: &str, stay: &NewStay, now: i64) -> Result<(), Error> {
    let newer = sql("id = ? and (seen_at < ? or (seen_at = ? and is_open = ?))")
        .bind(&stay.id)
        .bind(stay.seen_at)
        .bind(stay.seen_at)
        .bind(true);
    let change = update(tables.stay, newer)
        .set("session_id", &stay.session_id)
        .set("seen_at", stay.seen_at)
        .set("is_open", stay.is_open)
        .set("end_reason", stay.end_reason.as_deref())
        .set("is_estimated", stay.is_estimated)
        .set("updated_at", now);
    if tx.execute(change).await? > 0 {
        return Ok(());
    }
    let known = sql(format!("select id from {} where id = ?", tables.stay)).bind(&stay.id);
    if tx.fetch_optional::<serde_json::Value>(known).await?.is_some() {
        return Ok(());
    }
    let row = insert(tables.stay)
        .set("id", &stay.id)
        .set("session_id", &stay.session_id)
        .set("player_id", &stay.player_id)
        .set("server_id", server_id)
        .set("instance_id", &stay.instance_id)
        .set("world_id", stay.place.world_id.as_deref())
        .set("entered_at", stay.entered_at)
        .set("seen_at", stay.seen_at)
        .set("is_open", stay.is_open)
        .set("end_reason", stay.end_reason.as_deref())
        .set("is_estimated", stay.is_estimated)
        .set("updated_at", now);
    let row = if tables.has_realms {
        row.set("realm_id", stay.place.realm_id.as_deref()).set("universe_id", stay.place.universe_id.as_deref())
    } else {
        row
    };
    tx.execute(row.or_ignore(&["id"])).await?;
    for (kind, id) in scopes(server_id, &stay.place) {
        first_visit(tx, tables, kind, id, stay).await?;
    }
    Ok(())
}

fn scopes<'a>(server_id: &'a str, place: &'a Place) -> impl Iterator<Item = (&'static str, &'a str)> {
    [
        ("network", Some("")),
        ("server", Some(server_id)),
        ("realm", place.realm_id.as_deref()),
        ("universe", place.universe_id.as_deref()),
        ("world", place.world_id.as_deref()),
    ]
    .into_iter()
    .filter_map(|(kind, id)| Some((kind, id?)))
}

/// Stays may arrive in any order, so an earlier one moves the first visit back.
async fn first_visit(tx: &Db, tables: &ActivityTables, kind: &str, id: &str, stay: &NewStay) -> Result<(), Error> {
    let row = insert(tables.first)
        .set("scope_kind", kind)
        .set("scope_id", id)
        .set("player_id", &stay.player_id)
        .set("first_at", stay.entered_at);
    tx.execute(row.or_ignore(&["scope_kind", "scope_id", "player_id"])).await?;
    let later = sql("scope_kind = ? and scope_id = ? and player_id = ? and first_at > ?")
        .bind(kind)
        .bind(id)
        .bind(&stay.player_id)
        .bind(stay.entered_at);
    tx.execute(update(tables.first, later).set("first_at", stay.entered_at)).await?;
    Ok(())
}

/// Closes the stays of an earlier run of this server, and those nobody reported for a while.
/// They end when they were last seen, which is an estimate.
pub async fn recover(
    db: &Db,
    tables: &ActivityTables,
    server_id: &str,
    instance_id: &str,
    stale_millis: i64,
    at: Timestamp,
) -> Result<u64, Error> {
    let lost = sql("is_open = ? and ((server_id = ? and instance_id <> ?) or updated_at < ?)")
        .bind(true)
        .bind(server_id)
        .bind(instance_id)
        .bind(at.millis() - stale_millis);
    let change = update(tables.stay, lost)
        .set("is_open", false)
        .set("is_estimated", true)
        .set("end_reason", "interrupted")
        .set("updated_at", at.millis());
    db.execute(change).await
}

#[derive(Deserialize)]
struct LastStay {
    session_id: String,
    server_id: String,
    is_open: bool,
    is_estimated: bool,
    updated_at: i64,
}

/// The session a player who joins goes on with: they were on another server a moment ago, or
/// their server was lost. Only the clock of this server counts.
pub async fn session_to_continue(
    db: &Db,
    tables: &ActivityTables,
    player_id: &str,
    server_id: &str,
    gap_millis: i64,
    at: Timestamp,
) -> Result<Option<String>, Error> {
    let last = sql(format!("select session_id, server_id, is_open, is_estimated, updated_at from {}", tables.stay))
        .push(" where player_id = ? order by seen_at desc, id desc limit 1")
        .bind(player_id);
    let last: Option<LastStay> = db.fetch_optional(last).await?;
    Ok(last
        .filter(|stay| at.millis() - stay.updated_at <= gap_millis)
        .filter(|stay| stay.server_id != server_id || stay.is_open || stay.is_estimated)
        .map(|stay| stay.session_id))
}
