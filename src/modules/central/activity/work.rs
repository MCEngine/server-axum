//! Calculated reports, whose turn it is to calculate them, and the deletion of old rows.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::queries::Scope;
use super::tables::ActivityTables;
use crate::db::{Db, Error, insert, sql, update};
use crate::util::clock::Timestamp;

/// The state row that says who calculates reports and what is calculated.
const REPORTS: &str = "reports";
/// The state row that says from when on the stays are complete.
const STAYS: &str = "stays";
/// A row that was written while the last calculation read may have been missed by it.
const OVERLAP_MILLIS: i64 = 60_000;

/// The report of one scope in one day, month or year of a time zone.
pub struct Period {
    pub kind: &'static str,
    pub zone: String,
    pub scope: Scope,
    pub from: i64,
    pub to: i64,
    pub calculated_at: i64,
    pub report: String,
}

pub async fn save_periods(db: &Db, tables: &ActivityTables, periods: &[Period]) -> Result<(), Error> {
    const KEY: &[&str] = &["kind", "zone", "scope_kind", "scope_id", "from_at"];
    let tx = db.begin().await?;
    for period in periods {
        let row = insert(tables.period)
            .set("kind", period.kind)
            .set("zone", &period.zone)
            .set("scope_kind", period.scope.kind)
            .set("scope_id", &period.scope.id)
            .set("from_at", period.from)
            .set("to_at", period.to)
            .set("calculated_at", period.calculated_at)
            .set("report", &period.report)
            .or_update(KEY, &["to_at", "calculated_at", "report"]);
        tx.execute(row).await?;
    }
    tx.commit().await
}

pub struct PeriodQuery {
    pub kind: &'static str,
    pub zone: String,
    pub scope: Option<Scope>,
    pub from: i64,
    pub to: i64,
    pub limit: i64,
}

#[derive(Deserialize)]
struct Report {
    report: String,
}

/// The reports of the periods that begin in the range.
pub async fn periods(db: &Db, tables: &ActivityTables, query: PeriodQuery) -> Result<Vec<Value>, Error> {
    let mut rows = sql(format!("select report from {}", tables.period))
        .push(" where kind = ? and zone = ? and from_at >= ? and from_at < ?")
        .bind(query.kind)
        .bind(query.zone)
        .bind(query.from)
        .bind(query.to);
    if let Some(scope) = query.scope {
        rows = rows.push(" and scope_kind = ? and scope_id = ?").bind(scope.kind).bind(scope.id);
    }
    let rows = rows.push(" order by from_at, scope_kind, scope_id limit ?").bind(query.limit);
    let rows: Vec<Report> = db.fetch_all(rows).await?;
    rows.iter().map(|row| serde_json::from_str(&row.report).map_err(|error| Error::Decode(error.into()))).collect()
}

/// What the server whose turn it is has to know.
#[derive(Serialize)]
pub struct Work {
    pub now: i64,
    /// When the last finished calculation began.
    pub done_at: i64,
    /// When the earliest stay began that changed since then.
    pub earliest_changed: Option<i64>,
}

#[derive(Deserialize)]
struct State {
    done_at: i64,
}

async fn state(db: &Db, tables: &ActivityTables, name: &'static str) -> Result<i64, Error> {
    let row = sql(format!("select done_at from {} where name = ?", tables.state)).bind(name);
    Ok(db.fetch_optional::<State>(row).await?.map_or(0, |state| state.done_at))
}

/// Gives the calculation to one server at a time, until it finishes or `lease_millis` are over.
pub async fn claim(
    db: &Db,
    tables: &ActivityTables,
    holder: &str,
    lease_millis: i64,
    at: Timestamp,
) -> Result<Option<Work>, Error> {
    let now = at.millis();
    let row = insert(tables.state).set("name", REPORTS).set("until_at", 0_i64).set("done_at", 0_i64);
    db.execute(row.or_ignore(&["name"])).await?;
    let free = sql("name = ? and (until_at <= ? or holder = ?)").bind(REPORTS).bind(now).bind(holder);
    let change = update(tables.state, free).set("holder", holder).set("until_at", now + lease_millis);
    if db.execute(change).await? == 0 {
        return Ok(None);
    }
    #[derive(Deserialize)]
    struct Earliest {
        earliest: Option<i64>,
    }
    let done_at = state(db, tables, REPORTS).await?;
    let changed = sql(format!("select min(entered_at) as earliest from {} where updated_at >= ?", tables.stay))
        .bind(done_at - OVERLAP_MILLIS);
    let earliest_changed = db.fetch_one::<Earliest>(changed).await?.earliest;
    Ok(Some(Work { now, done_at, earliest_changed }))
}

/// Remembers what is calculated, unless another server took over.
pub async fn finish(db: &Db, tables: &ActivityTables, holder: &str, done_at: i64) -> Result<bool, Error> {
    let mine = sql("name = ? and holder = ?").bind(REPORTS).bind(holder);
    Ok(db.execute(update(tables.state, mine).set("done_at", done_at).set("until_at", 0_i64)).await? > 0)
}

/// From when on every stay is still here.
pub async fn stays_since(db: &Db, tables: &ActivityTables) -> Result<i64, Error> {
    state(db, tables, STAYS).await
}

/// Deletes at most `limit` rows that are older than `before`, and answers how many there were.
pub async fn prune(db: &Db, tables: &ActivityTables, data: &str, before: i64, limit: i64) -> Result<u64, Error> {
    let (table, time) = match data {
        "events" => (tables.event, "occurred_at"),
        "audit" => (tables.audit, "occurred_at"),
        "samples" => (tables.sample, "taken_at"),
        "stays" => (tables.stay, "entered_at"),
        _ => {
            // Few and small, one for each scope and day.
            return db.execute(sql(format!("delete from {} where from_at < ?", tables.period)).bind(before)).await;
        }
    };
    if data == "stays" {
        let row = insert(tables.state).set("name", STAYS).set("until_at", 0_i64).set("done_at", before);
        db.execute(row.or_ignore(&["name"])).await?;
        let earlier = sql("name = ? and done_at < ?").bind(STAYS).bind(before);
        db.execute(update(tables.state, earlier).set("done_at", before)).await?;
    }
    #[derive(Deserialize)]
    struct Row {
        id: String,
    }
    let old =
        sql(format!("select id from {table} where {time} < ? order by {time}, id limit ?")).bind(before).bind(limit);
    let ids: Vec<Row> = db.fetch_all(old).await?;
    if ids.is_empty() {
        return Ok(0);
    }
    db.execute(sql(format!("delete from {table} where id in ")).push_list(ids.into_iter().map(|row| row.id))).await
}
