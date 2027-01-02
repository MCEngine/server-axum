//! Reads the bodies of the log routes.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value};

use super::repository::{AUDIT, Batch, Cursor, EntryQuery, NewEntry};
use super::statistics::{Group, StatisticQuery};
use crate::http::{Fields, Validated};
use crate::modules::central::http::uuid;
use crate::util::clock::Timestamp;

const MAX_BATCH: usize = 1000;
const MAX_ENTRIES: i64 = 500;
const MAX_BUCKETS: usize = 400;
const MAX_ROWS: i64 = 2000;
const MAX_SUBJECT: usize = 64;
const MAX_ATTRIBUTES: usize = 32;
const MAX_ATTRIBUTE: usize = 500;
/// The clock of a game server may be ahead a little.
const MAX_AHEAD_MILLIS: i64 = 3_600_000;

const CATEGORIES: &[&str] = &["activity", "operation", "integrity", AUDIT];
/// The least important first.
const SEVERITIES: &[&str] = &["debug", "info", "warning", "error", "critical"];

/// `player.joined` or `log.error`.
static CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[a-z][a-z0-9_.]{0,63}$").expect("a pattern"));

/// `2027-01-02`.
static DAY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{4}-\d{2}-\d{2}$").expect("a pattern"));
/// A day, a month or a year.
static BUCKET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{4}(-\d{2}){0,2}$").expect("a pattern"));

fn code(field: Validated<'_, String>) -> Validated<'_, String> {
    field.matches(&CODE, "Not a name.")
}

/// A field this server does not know is left out, so a newer plugin can still write.
pub fn batch(fields: &mut Fields<'_>, now: i64) -> Batch {
    Batch {
        server_id: uuid(fields.text("server_id")).required(),
        instance_id: uuid(fields.text("instance_id")).required(),
        entries: fields
            .field("entries")
            .list()
            .min(1)
            .max(MAX_BATCH)
            .each(|row| row.object(|row| entry(row, now)).required())
            .required(),
    }
}

fn entry(row: &mut Fields<'_>, now: i64) -> NewEntry {
    let occurred_at = row.int("occurred_at").min(0).max(now + MAX_AHEAD_MILLIS).required();
    let attributes = attributes(row);
    let is_done = !matches!(attributes.get("result").and_then(Value::as_str), Some("refused" | "failed"));
    NewEntry {
        id: uuid(row.text("id")).required(),
        plugin: row.text("plugin").min(1).max(64).required(),
        plugin_version: row.text("plugin_version").min(1).max(64).required(),
        event_type: code(row.text("event_type")).required(),
        category: row.choice("category", CATEGORIES).required().to_owned(),
        severity: row.choice("severity", SEVERITIES).required().to_owned(),
        source: row.text("source").min(1).max(32).required(),
        occurred_at,
        player_id: uuid(row.text("player_id")).nullish(),
        actor_type: row.text("actor_type").min(1).max(16).required(),
        actor_id: uuid(row.text("actor_id")).nullish(),
        actor_name: row.text("actor_name").max(64).nullish(),
        correlation_id: uuid(row.text("correlation_id")).nullish(),
        attributes: Value::Object(attributes).to_string(),
        day: row.text("day").matches(&DAY, "Not a day.").nullish().unwrap_or_else(|| {
            Timestamp::from_millis(occurred_at).map_or_else(String::new, |at| at.to_string()[..10].to_owned())
        }),
        subject: row.text("subject").max(MAX_SUBJECT).nullish().unwrap_or_default(),
        amount: row.number("amount").nullish().unwrap_or_default(),
        is_done,
    }
}

fn attributes(row: &mut Fields<'_>) -> Map<String, Value> {
    let entries = row
        .field("attributes")
        .map(|entry| Value::String(entry.text().max(MAX_ATTRIBUTE).required()))
        .check(|entries| entries.len() <= MAX_ATTRIBUTES, "At most 32 entries.")
        .check(|entries| entries.iter().all(|(key, _)| (1..=64).contains(&key.len())), "A name has 1 to 64 characters.")
        .default(Vec::new());
    entries.into_iter().collect()
}

pub fn query(fields: &mut Fields<'_>) -> EntryQuery {
    EntryQuery {
        plugin: fields.text("plugin").max(64).nullish(),
        is_audit: fields.boolean("audit").required(),
        from: fields.int("from").min(0).required(),
        to: fields.int("to").min(0).required(),
        event_type: fields.text("event_type").max(64).nullish(),
        player_id: uuid(fields.text("player_id")).nullish(),
        server_id: uuid(fields.text("server_id")).nullish(),
        severities: severities(fields),
        before: fields
            .field("before")
            .object(|cursor| Cursor { at: cursor.int("at").min(0).required(), id: uuid(cursor.text("id")).required() })
            .nullish(),
        limit: fields.int("limit").min(1).max(MAX_ENTRIES).required(),
    }
}

pub fn statistics(fields: &mut Fields<'_>) -> StatisticQuery {
    StatisticQuery {
        plugin: fields.text("plugin").max(64).nullish(),
        event_type: fields.text("event_type").max(64).nullish(),
        player_id: uuid(fields.text("player_id")).nullish(),
        subject: fields.text("subject").min(1).max(MAX_SUBJECT).nullish(),
        buckets: fields
            .field("buckets")
            .list()
            .min(1)
            .max(MAX_BUCKETS)
            .each(|bucket| bucket.text().matches(&BUCKET, "Not a day, month or year.").required())
            .required(),
        group: match fields.choice("group", &["type", "player", "subject", "bucket"]).required() {
            "player" => Group::Player,
            "subject" => Group::Subject,
            "bucket" => Group::Bucket,
            _ => Group::Type,
        },
        by_amount: fields.boolean("by_amount").nullish().unwrap_or_default(),
        limit: fields.int("limit").min(1).max(MAX_ROWS).required(),
    }
}

/// Every severity from `min_severity` on; none of them named means all.
fn severities(fields: &mut Fields<'_>) -> Vec<&'static str> {
    let least = fields.choice("min_severity", SEVERITIES).nullish();
    least.map_or(Vec::new(), |least| SEVERITIES.iter().copied().skip_while(|severity| *severity != least).collect())
}
