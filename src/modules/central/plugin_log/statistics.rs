//! Ready sums of the log: how often something happened and how much it was about, for a day, a
//! month and a year. They are added up while entries arrive, so a question reads a few rows and
//! not the log, and they stay when the entries are deleted.
//!
//! An empty `player_id` is the row of all players, and an empty `subject` that of all subjects.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::repository::NewEntry;
use crate::db::{Db, Error, Merge, insert, sql};

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Key<'a> {
    bucket: &'a str,
    plugin: &'a str,
    player_id: &'a str,
    subject: &'a str,
    event_type: &'a str,
}

struct Sum {
    times: i64,
    amount_in: f64,
    amount_out: f64,
    first_at: i64,
    last_at: i64,
}

/// Counts entries that were not stored before.
pub async fn add(db: &Db, entries: impl Iterator<Item = &NewEntry>) -> Result<(), Error> {
    // Sorted, so two servers that count at the same time lock the rows in the same order.
    let mut sums: BTreeMap<Key<'_>, Sum> = BTreeMap::new();
    for entry in entries.filter(|entry| entry.is_done) {
        let player = entry.player_id.as_deref().or(entry.actor_id.as_deref()).unwrap_or_default();
        let buckets = [&entry.day[..], &entry.day[..7], &entry.day[..4]];
        for (bucket, player_id, subject) in rows(buckets, player, &entry.subject) {
            let key = Key { bucket, plugin: &entry.plugin, player_id, subject, event_type: &entry.event_type };
            let at = entry.occurred_at;
            let sum =
                sums.entry(key).or_insert(Sum { times: 0, amount_in: 0.0, amount_out: 0.0, first_at: at, last_at: at });
            sum.times += 1;
            sum.amount_in += entry.amount.max(0.0);
            sum.amount_out += (-entry.amount).max(0.0);
            sum.first_at = sum.first_at.min(at);
            sum.last_at = sum.last_at.max(at);
        }
    }
    for (key, sum) in sums {
        let row = insert("plugin_statistic")
            .set("bucket", key.bucket)
            .set("plugin", key.plugin)
            .set("player_id", key.player_id)
            .set("subject", key.subject)
            .set("event_type", key.event_type)
            .set("times", sum.times)
            .set("amount_in", sum.amount_in)
            .set("amount_out", sum.amount_out)
            .set("first_at", sum.first_at)
            .set("last_at", sum.last_at);
        let merged = vec![
            ("times", Merge::Add),
            ("amount_in", Merge::Add),
            ("amount_out", Merge::Add),
            ("first_at", Merge::Least),
            ("last_at", Merge::Greatest),
        ];
        db.execute(row.or_merge(&["bucket", "plugin", "player_id", "subject", "event_type"], merged)).await?;
    }
    Ok(())
}

/// Every row one entry counts in: its own, and those of all players and of all subjects.
fn rows<'a>(buckets: [&'a str; 3], player: &'a str, subject: &'a str) -> Vec<(&'a str, &'a str, &'a str)> {
    let mut rows = Vec::new();
    for bucket in buckets {
        for player in if player.is_empty() { vec![""] } else { vec!["", player] } {
            rows.push((bucket, player, ""));
            if !subject.is_empty() {
                rows.push((bucket, player, subject));
            }
        }
    }
    rows
}

pub enum Group {
    Type,
    Player,
    Subject,
    Bucket,
}

pub struct StatisticQuery {
    pub plugin: Option<String>,
    pub event_type: Option<String>,
    pub player_id: Option<String>,
    pub subject: Option<String>,
    /// Days, months and years that do not overlap. Their sums are added up.
    pub buckets: Vec<String>,
    /// What one row of the answer is about.
    pub group: Group,
    /// Whether the largest amount comes first, and not the most times.
    pub by_amount: bool,
    pub limit: i64,
}

#[derive(Serialize, Deserialize)]
pub struct StatisticRow {
    /// The player, the subject, the bucket or the type.
    name: String,
    event_type: String,
    times: i64,
    amount_in: f64,
    amount_out: f64,
    first_at: i64,
    last_at: i64,
}

pub async fn find(db: &Db, query: StatisticQuery) -> Result<Vec<StatisticRow>, Error> {
    let (name, is_player, is_subject) = match query.group {
        Group::Type => ("event_type", false, false),
        Group::Player => ("player_id", true, false),
        Group::Subject => ("subject", false, true),
        Group::Bucket => ("bucket", false, false),
    };
    let statement = sql(format!(
        "select {name} as name, event_type, cast(sum(times) as {BIGINT}) as times, sum(amount_in) as amount_in, \
         sum(amount_out) as amount_out, min(first_at) as first_at, max(last_at) as last_at \
         from plugin_statistic where bucket in ",
        BIGINT = bigint(db)
    ))
    .push_list(query.buckets)
    .push_some(" and plugin = ?", query.plugin)
    .push_some(" and event_type = ?", query.event_type);
    let statement = only(statement, "player_id", query.player_id, is_player);
    let statement = only(statement, "subject", query.subject, is_subject);
    let order = match (&query.group, query.by_amount) {
        (Group::Bucket, _) => "name, times desc",
        (_, true) => "amount_in desc, times desc, name",
        (_, false) => "times desc, name",
    };
    let end = format!(" group by {name}, event_type order by {order}, event_type limit ?");
    db.fetch_all(statement.push(&end).bind(query.limit)).await
}

/// One value, every value when the answer names them, or the row of all of them.
fn only(statement: crate::db::Sql, column: &str, value: Option<String>, is_named: bool) -> crate::db::Sql {
    match value {
        None if is_named => statement.push(&format!(" and {column} <> ''")),
        value => statement.push(&format!(" and {column} = ?")).bind(value.unwrap_or_default()),
    }
}

/// A sum of whole numbers is a decimal in PostgreSQL and MySQL.
fn bigint(db: &Db) -> &'static str {
    use crate::config::DatabaseProvider::{Mariadb, Mysql, Postgresql, Sqlite};
    match db.provider() {
        Sqlite | Postgresql => "bigint",
        Mysql | Mariadb => "signed",
    }
}
