//! Reads the bodies of the activity routes.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value};

use super::queries::{Cursor, Scope};
use super::records::{AUDIT, Batch, NewEvent, NewSample, NewStay, Place};
use super::work::Period;
use crate::http::{Fields, Slot, Validated};
use crate::modules::central::http::uuid;

/// The most rows of one kind in one batch.
const MAX_BATCH: usize = 1000;
const MAX_ATTRIBUTES: usize = 32;
const MAX_ATTRIBUTE: usize = 500;
/// The clock of a game server may be ahead a little. More would put rows where no report looks.
const MAX_AHEAD_MILLIS: i64 = 3_600_000;
const MAX_REPORT: usize = 65_536;

pub const KINDS: &[&str] = &["day", "month", "year"];
const CATEGORIES: &[&str] = &["activity", "operation", "integrity", AUDIT];
const SEVERITIES: &[&str] = &["debug", "info", "warning", "error", "critical"];
const SCOPES: &[&str] = &["network", "server", "world", "realm", "universe"];

/// `player.joined` or `admin.access_rule.changed`.
static CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[a-z][a-z0-9_.]{0,63}$").expect("a pattern"));

fn code(field: Validated<'_, String>) -> Validated<'_, String> {
    field.matches(&CODE, "Not a name.")
}

fn id(fields: &mut Fields<'_>, name: &str) -> String {
    uuid(fields.text(name)).required()
}

fn optional_id(fields: &mut Fields<'_>, name: &str) -> Option<String> {
    uuid(fields.text(name)).nullish()
}

/// A time in milliseconds since 1970.
pub fn time(fields: &mut Fields<'_>, name: &str) -> i64 {
    fields.int(name).min(0).required()
}

pub fn past(fields: &mut Fields<'_>, name: &str, now: i64) -> i64 {
    fields.int(name).min(0).max(now + MAX_AHEAD_MILLIS).required()
}

/// A plugin without realms that names one is wrong, and hears it.
pub fn place(fields: &mut Fields<'_>, has_realms: bool) -> Place {
    let place = Place {
        realm_id: optional_id(fields, "realm_id"),
        universe_id: optional_id(fields, "universe_id"),
        world_id: optional_id(fields, "world_id"),
    };
    if !has_realms && (place.realm_id.is_some() || place.universe_id.is_some()) {
        fields.issue("realm_id", "This plugin has no realms and no universes.");
    }
    place
}

/// A field this server does not know is left out, so a newer plugin can still write.
pub fn batch(fields: &mut Fields<'_>, has_realms: bool, now: i64) -> Batch {
    Batch {
        server_id: id(fields, "server_id"),
        events: rows(fields.field("events"), |row| event(row, has_realms, now)),
        stays: rows(fields.field("stays"), |row| stay(row, has_realms, now)),
        samples: rows(fields.field("samples"), |row| sample(row, now)),
    }
}

fn rows<T>(field: Slot<'_>, mut read: impl FnMut(&mut Fields<'_>) -> T) -> Vec<T> {
    field.list().max(MAX_BATCH).each(|row| row.object(&mut read).required()).default(Vec::new())
}

fn event(row: &mut Fields<'_>, has_realms: bool, now: i64) -> NewEvent {
    NewEvent {
        id: id(row, "id"),
        event_type: code(row.text("event_type")).required(),
        event_version: row.int("event_version").min(1).max(1_000_000).required(),
        category: row.choice("category", CATEGORIES).required().to_owned(),
        severity: row.choice("severity", SEVERITIES).required().to_owned(),
        source: row.text("source").min(1).max(32).required(),
        occurred_at: past(row, "occurred_at", now),
        network_id: row.text("network_id").min(1).max(64).required(),
        plugin_version: row.text("plugin_version").min(1).max(64).required(),
        instance_id: id(row, "instance_id"),
        place: place(row, has_realms),
        player_id: optional_id(row, "player_id"),
        session_id: optional_id(row, "session_id"),
        correlation_id: optional_id(row, "correlation_id"),
        attributes: entries(row, "attributes", |entry| Value::String(entry.text().max(MAX_ATTRIBUTE).required())),
        schema_version: row.int("schema_version").min(1).max(1_000_000).required(),
    }
}

fn entries(row: &mut Fields<'_>, name: &str, read: impl FnMut(Slot<'_>) -> Value) -> String {
    let entries = row
        .field(name)
        .map(read)
        .check(|entries| entries.len() <= MAX_ATTRIBUTES, "At most 32 entries.")
        .check(|entries| entries.iter().all(|(key, _)| (1..=64).contains(&key.len())), "A name has 1 to 64 characters.")
        .default(Vec::new());
    Value::Object(entries.into_iter().collect::<Map<_, _>>()).to_string()
}

fn stay(row: &mut Fields<'_>, has_realms: bool, now: i64) -> NewStay {
    let stay = NewStay {
        id: id(row, "id"),
        session_id: id(row, "session_id"),
        player_id: id(row, "player_id"),
        instance_id: id(row, "instance_id"),
        place: place(row, has_realms),
        entered_at: past(row, "entered_at", now),
        seen_at: past(row, "seen_at", now),
        is_open: row.boolean("is_open").required(),
        end_reason: row.text("end_reason").min(1).max(32).nullish(),
        is_estimated: row.boolean("is_estimated").required(),
    };
    if stay.seen_at < stay.entered_at {
        row.issue("seen_at", "Before entered_at.");
    }
    stay
}

fn sample(row: &mut Fields<'_>, now: i64) -> NewSample {
    NewSample {
        id: id(row, "id"),
        instance_id: id(row, "instance_id"),
        world_id: optional_id(row, "world_id"),
        taken_at: past(row, "taken_at", now),
        metrics: entries(row, "metrics", |entry| Value::from(entry.number().required())),
    }
}

/// The last row of the page before.
pub fn cursor(field: Slot<'_>) -> Option<Cursor> {
    field.object(|cursor| Cursor { at: time(cursor, "at"), id: id(cursor, "id") }).nullish()
}

pub fn scope(field: Slot<'_>, has_realms: bool) -> Option<Scope> {
    field.object(|fields| scope_fields(fields, "kind", "id", has_realms)).nullish()
}

fn scope_fields(fields: &mut Fields<'_>, kind_name: &str, id_name: &str, has_realms: bool) -> Scope {
    let kind = fields.choice(kind_name, SCOPES).required();
    if !has_realms && matches!(kind, "realm" | "universe") {
        fields.issue(kind_name, "This plugin has no realms and no universes.");
    }
    let id = if kind == "network" { String::new() } else { id(fields, id_name) };
    Scope { kind, id }
}

pub fn periods(field: Slot<'_>, has_realms: bool) -> Vec<Period> {
    let read = |row: &mut Fields<'_>| Period {
        kind: row.choice("kind", KINDS).required(),
        zone: zone(row),
        scope: scope_fields(row, "scope_kind", "scope_id", has_realms),
        from: time(row, "from"),
        to: time(row, "to"),
        calculated_at: time(row, "calculated_at"),
        report: row
            .field("report")
            .any()
            .check(Value::is_object, "Not an object.")
            .map(String::new(), |report| report.to_string())
            .check(|report| report.len() <= MAX_REPORT, "Too large.")
            .required(),
    };
    rows(field, read)
}

/// The name of a time zone, such as `Asia/Bangkok`.
pub fn zone(fields: &mut Fields<'_>) -> String {
    fields.text("zone").min(1).max(64).required()
}
