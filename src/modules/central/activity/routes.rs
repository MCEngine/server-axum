//! The routes under `{base}/activity`. All of them take a JSON body.

use axum::extract::State;
use axum::routing::{MethodRouter, get, post, put};
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use super::queries::{self, EventQuery, SampleQuery, StayQuery};
use super::tables::{ActivityFamily, ActivityTables};
use super::work::{self, PeriodQuery};
use super::{fields, records, server_types};
use crate::db::sql;
use crate::error::Result;
use crate::http::{Fields, JsonBody};
use crate::modules::central::http::uuid;
use crate::modules::central::keys::CentralCaller;
use crate::modules::central::servers;
use crate::state::AppState;
use crate::util::clock::Timestamp;

const MAX_EVENTS: i64 = 500;
const MAX_ROWS: i64 = 5000;
const HOUR_MILLIS: i64 = 3_600_000;

type Answer = Result<Json<Value>>;

/// `parcels` is the table of the items on their way, whose backlog is a sign of health.
pub fn activity_routes<F: ActivityFamily>(parcels: &'static str) -> Router<AppState> {
    let routes: [(&str, MethodRouter<AppState>); 15] = [
        ("/record", post(record::<F>)),
        ("/session", post(session::<F>)),
        ("/recover", post(recover::<F>)),
        ("/events", post(events::<F>)),
        ("/stays", post(stays::<F>)),
        ("/samples", post(samples::<F>)),
        ("/new-players", post(new_players::<F>)),
        ("/cohort", post(cohort::<F>)),
        ("/first-seen", post(first_seen::<F>)),
        ("/periods", put(save_periods::<F>).post(periods::<F>)),
        ("/server-types", put(save_server_type::<F>).post(server_types::<F>)),
        ("/work/claim", post(claim::<F>)),
        ("/work/finish", post(finish::<F>)),
        ("/prune", post(prune::<F>)),
        ("/health", get(move |app: State<AppState>| health::<F>(app, parcels))),
    ];
    routes.into_iter().fold(Router::new(), |all, (path, route)| all.route(&format!("/activity{path}"), route))
}

fn tables<F: ActivityFamily>() -> &'static ActivityTables {
    F::ACTIVITY
}

fn limit(fields: &mut Fields<'_>, most: i64) -> i64 {
    fields.int("limit").min(1).max(most).required()
}

fn range(fields: &mut Fields<'_>) -> (i64, i64) {
    (fields::time(fields, "from"), fields::time(fields, "to"))
}

async fn record<F: ActivityFamily>(
    State(app): State<AppState>,
    Extension(caller): Extension<CentralCaller>,
    body: JsonBody,
) -> Answer {
    let mut fields = body.fields();
    let batch = fields::batch(&mut fields, tables::<F>().has_realms, app.now().millis());
    fields.finish()?;
    servers::require_own(&app.db, tables::<F>().server, &caller, &batch.server_id, app.now()).await?;
    records::store(&app.db, tables::<F>(), &batch, app.now()).await?;
    Ok(Json(json!({ "recorded": batch.events.len() + batch.stays.len() + batch.samples.len() })))
}

async fn session<F: ActivityFamily>(State(app): State<AppState>, body: JsonBody) -> Answer {
    let mut fields = body.fields();
    let player_id = uuid(fields.text("player_id")).required();
    let server_id = uuid(fields.text("server_id")).required();
    let gap = fields.int("gap_millis").min(0).max(HOUR_MILLIS).required();
    fields.strict();
    fields.finish()?;
    let session = records::session_to_continue(&app.db, tables::<F>(), &player_id, &server_id, gap, app.now()).await?;
    Ok(Json(json!({ "session_id": session })))
}

async fn recover<F: ActivityFamily>(
    State(app): State<AppState>,
    Extension(caller): Extension<CentralCaller>,
    body: JsonBody,
) -> Answer {
    let mut fields = body.fields();
    let server_id = uuid(fields.text("server_id")).required();
    let instance_id = uuid(fields.text("instance_id")).required();
    // A server that is only slow must not lose its stays.
    let stale = fields.int("stale_millis").min(60_000).required();
    fields.strict();
    fields.finish()?;
    servers::require_own(&app.db, tables::<F>().server, &caller, &server_id, app.now()).await?;
    let closed = records::recover(&app.db, tables::<F>(), &server_id, &instance_id, stale, app.now()).await?;
    Ok(Json(json!({ "closed": closed })))
}

async fn events<F: ActivityFamily>(State(app): State<AppState>, body: JsonBody) -> Answer {
    let mut fields = body.fields();
    let (from, to) = range(&mut fields);
    let query = EventQuery {
        is_audit: fields.boolean("audit").required(),
        from,
        to,
        event_type: fields.text("event_type").max(64).nullish(),
        player_id: uuid(fields.text("player_id")).nullish(),
        server_id: uuid(fields.text("server_id")).nullish(),
        place: fields::place(&mut fields, tables::<F>().has_realms),
        before: fields::cursor(fields.field("before")),
        limit: limit(&mut fields, MAX_EVENTS),
    };
    fields.strict();
    fields.finish()?;
    Ok(Json(json!({ "events": queries::events(&app.db, tables::<F>(), query).await? })))
}

async fn stays<F: ActivityFamily>(State(app): State<AppState>, body: JsonBody) -> Answer {
    let mut fields = body.fields();
    let (from, to) = range(&mut fields);
    let query = StayQuery {
        from,
        to,
        player_id: uuid(fields.text("player_id")).nullish(),
        scope: fields::scope(fields.field("scope"), tables::<F>().has_realms),
        after: fields::cursor(fields.field("after")),
        limit: limit(&mut fields, MAX_ROWS),
    };
    fields.strict();
    fields.finish()?;
    Ok(Json(json!({ "stays": queries::stays(&app.db, tables::<F>(), query).await? })))
}

async fn samples<F: ActivityFamily>(State(app): State<AppState>, body: JsonBody) -> Answer {
    let mut fields = body.fields();
    let (from, to) = range(&mut fields);
    let query = SampleQuery {
        from,
        to,
        server_id: uuid(fields.text("server_id")).nullish(),
        after: fields::cursor(fields.field("after")),
        limit: limit(&mut fields, MAX_ROWS),
    };
    fields.strict();
    fields.finish()?;
    Ok(Json(json!({ "samples": queries::samples(&app.db, tables::<F>(), query).await? })))
}

async fn new_players<F: ActivityFamily>(State(app): State<AppState>, body: JsonBody) -> Answer {
    let mut fields = body.fields();
    let (from, to) = range(&mut fields);
    fields.strict();
    fields.finish()?;
    Ok(Json(json!({ "scopes": queries::new_players(&app.db, tables::<F>(), from, to).await? })))
}

async fn cohort<F: ActivityFamily>(State(app): State<AppState>, body: JsonBody) -> Answer {
    let mut fields = body.fields();
    let (from, to) = range(&mut fields);
    let after = uuid(fields.text("after")).nullish();
    let limit = limit(&mut fields, MAX_ROWS);
    fields.strict();
    fields.finish()?;
    Ok(Json(json!({ "players": queries::cohort(&app.db, tables::<F>(), from, to, after, limit).await? })))
}

async fn first_seen<F: ActivityFamily>(State(app): State<AppState>, body: JsonBody) -> Answer {
    let mut fields = body.fields();
    let player_id = uuid(fields.text("player_id")).required();
    fields.strict();
    fields.finish()?;
    Ok(Json(json!({ "first_seen": queries::first_seen(&app.db, tables::<F>(), &player_id).await? })))
}

async fn save_periods<F: ActivityFamily>(State(app): State<AppState>, body: JsonBody) -> Answer {
    let mut fields = body.fields();
    let periods = fields::periods(fields.field("periods"), tables::<F>().has_realms);
    fields.strict();
    fields.finish()?;
    work::save_periods(&app.db, tables::<F>(), &periods).await?;
    Ok(Json(json!({ "saved": periods.len() })))
}

async fn periods<F: ActivityFamily>(State(app): State<AppState>, body: JsonBody) -> Answer {
    let mut fields = body.fields();
    let (from, to) = range(&mut fields);
    let query = PeriodQuery {
        kind: fields.choice("kind", fields::KINDS).required(),
        zone: fields::zone(&mut fields),
        scope: fields::scope(fields.field("scope"), tables::<F>().has_realms),
        from,
        to,
        limit: limit(&mut fields, MAX_ROWS),
    };
    fields.strict();
    fields.finish()?;
    Ok(Json(json!({ "reports": work::periods(&app.db, tables::<F>(), query).await? })))
}

async fn save_server_type<F: ActivityFamily>(
    State(app): State<AppState>,
    Extension(caller): Extension<CentralCaller>,
    body: JsonBody,
) -> Answer {
    let mut fields = body.fields();
    let server_id = uuid(fields.text("server_id")).required();
    let server_type = fields.text("server_type").min(1).max(64).required();
    let since = fields::past(&mut fields, "since_at", app.now().millis());
    fields.strict();
    fields.finish()?;
    servers::require_own(&app.db, tables::<F>().server, &caller, &server_id, app.now()).await?;
    server_types::save(&app.db, tables::<F>(), &server_id, &server_type, since).await?;
    Ok(Json(json!({ "server_type": server_type })))
}

async fn server_types<F: ActivityFamily>(State(app): State<AppState>, body: JsonBody) -> Answer {
    let mut fields = body.fields();
    let limit = limit(&mut fields, MAX_ROWS);
    fields.strict();
    fields.finish()?;
    Ok(Json(json!({ "servers": server_types::newest(&app.db, tables::<F>(), limit).await? })))
}

async fn claim<F: ActivityFamily>(State(app): State<AppState>, body: JsonBody) -> Answer {
    let mut fields = body.fields();
    let holder = uuid(fields.text("holder")).required();
    let lease = fields.int("lease_millis").min(1000).max(24 * HOUR_MILLIS).required();
    fields.strict();
    fields.finish()?;
    Ok(Json(json!({ "work": work::claim(&app.db, tables::<F>(), &holder, lease, app.now()).await? })))
}

async fn finish<F: ActivityFamily>(State(app): State<AppState>, body: JsonBody) -> Answer {
    let mut fields = body.fields();
    let holder = uuid(fields.text("holder")).required();
    let done_at = fields::time(&mut fields, "done_at");
    fields.strict();
    fields.finish()?;
    Ok(Json(json!({ "finished": work::finish(&app.db, tables::<F>(), &holder, done_at).await? })))
}

async fn prune<F: ActivityFamily>(State(app): State<AppState>, body: JsonBody) -> Answer {
    const DATA: &[&str] = &["events", "audit", "stays", "samples", "periods"];
    let mut fields = body.fields();
    let data = fields.choice("data", DATA).required();
    let before = fields::time(&mut fields, "before");
    let limit = limit(&mut fields, MAX_ROWS);
    fields.strict();
    fields.finish()?;
    Ok(Json(json!({ "deleted": work::prune(&app.db, tables::<F>(), data, before, limit).await? })))
}

/// The items on their way that did not arrive yet, and from when on the stays are complete.
async fn health<F: ActivityFamily>(State(app): State<AppState>, parcels: &'static str) -> Answer {
    #[derive(Deserialize)]
    struct Waiting {
        waiting: i64,
        oldest: Option<Timestamp>,
    }
    let waiting =
        sql(format!("select count(*) as waiting, min(created_at) as oldest from {parcels} where finished_at is null"));
    let waiting: Waiting = app.db.fetch_one(waiting).await?;
    Ok(Json(json!({
        "parcels": waiting.waiting,
        "oldest_parcel_millis": waiting.oldest.map(|oldest| app.now().millis() - oldest.millis()),
        "stays_since": work::stays_since(&app.db, tables::<F>()).await?,
    })))
}
