//! The routes of instances, leases, placement and transfers.

use std::sync::LazyLock;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use regex::Regex;
use serde_json::{Value, json};

use super::leases;
use super::liveness::{pick_instance, stale_since};
use super::registry::{self, Registration};
use super::tickets::{self, Transfer};
use crate::error::{Error, Result};
use crate::http::JsonBody;
use crate::modules::central::http::{AccountKey, account_type, uuid};
use crate::modules::central::universe::{PathNames, require_world};
use crate::state::AppState;

static HOST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9.\-:\[\]]{1,255}$").expect("a pattern"));
static TICKET: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[A-Za-z0-9_-]{43}$").expect("a pattern"));

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/instances", get(list))
        .route("/instances/{serverId}", put(register).delete(deregister))
        .route("/instances/{serverId}/heartbeat", post(beat))
        .route("/worlds/{worldId}/lease", post(acquire_lease).put(renew_lease).delete(release_lease))
        .route("/worlds/{worldId}/placement", get(place))
        .route("/transfers", post(issue_ticket))
        .route("/transfers/consume", post(consume_ticket))
}

async fn list(State(app): State<AppState>) -> Result<Json<Value>> {
    let now = app.now();
    let instances = registry::list(&app.db, now).await?;
    let view = |instance: &registry::Instance| {
        let mut view = json!(instance);
        view["alive"] = (instance.heartbeat_at > stale_since(now)).into();
        view
    };
    Ok(Json(json!({ "instances": instances.iter().map(view).collect::<Vec<_>>() })))
}

async fn register(State(app): State<AppState>, path: PathNames, body: JsonBody) -> Result<Json<Value>> {
    let server_id = path.uuid("serverId")?;
    let mut fields = body.fields();
    let registration = Registration {
        name: fields.text("name").trim().min(1).max(64).required(),
        host: fields.text("host").matches(&HOST, "Not a host name or address.").required(),
        port: fields.int("port").min(1).max(65_535).required(),
        max_worlds: fields.int("max_worlds").min(1).max(1000).required(),
    };
    fields.strict();
    fields.finish()?;
    let instance = registry::register(&app.db, &server_id, &registration, app.now()).await?;
    Ok(Json(json!({ "instance": instance })))
}

async fn beat(State(app): State<AppState>, path: PathNames) -> Result<Json<Value>> {
    let now = app.now();
    if !registry::beat(&app.db, &path.uuid("serverId")?, now).await? {
        return Err(no_such_instance());
    }
    Ok(Json(json!({ "heartbeat_at": now })))
}

async fn deregister(State(app): State<AppState>, path: PathNames) -> Result<Json<Value>> {
    let deregistered = registry::deregister(&app.db, &path.uuid("serverId")?).await?;
    Ok(Json(json!({ "deregistered": deregistered })))
}

async fn acquire_lease(State(app): State<AppState>, path: PathNames, body: JsonBody) -> Result<Json<Value>> {
    let (server_id, ttl_seconds) = lease_request(&body)?;
    let now = app.now();
    let expires_at = now.plus_seconds(ttl_seconds);
    leases::acquire(&app.db, &path.uuid("worldId")?, &server_id, expires_at, now).await?;
    Ok(Json(json!({ "lease": { "server_id": server_id, "expires_at": expires_at } })))
}

async fn renew_lease(State(app): State<AppState>, path: PathNames, body: JsonBody) -> Result<Json<Value>> {
    let (server_id, ttl_seconds) = lease_request(&body)?;
    let expires_at = app.now().plus_seconds(ttl_seconds);
    if !leases::renew(&app.db, &path.uuid("worldId")?, &server_id, expires_at).await? {
        return Err(Error::conflict("lease_not_held", "This instance no longer holds the lease of this world."));
    }
    Ok(Json(json!({ "lease": { "server_id": server_id, "expires_at": expires_at } })))
}

fn lease_request(body: &JsonBody) -> Result<(String, i64)> {
    let mut fields = body.fields();
    let server_id = uuid(fields.text("server_id")).required();
    let ttl_seconds = fields.int("ttl_seconds").min(5).max(600).default(30);
    fields.strict();
    fields.finish()?;
    Ok((server_id, ttl_seconds))
}

async fn release_lease(State(app): State<AppState>, path: PathNames, body: JsonBody) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let server_id = uuid(fields.text("server_id")).required();
    fields.strict();
    fields.finish()?;
    Ok(Json(json!({ "released": leases::release(&app.db, &path.uuid("worldId")?, &server_id).await? })))
}

/// Where a world is loaded, or where it should be.
async fn place(State(app): State<AppState>, path: PathNames) -> Result<Json<Value>> {
    let now = app.now();
    if let Some(location) = leases::locate(&app.db, &path.uuid("worldId")?, now).await? {
        let leases::WorldLocation { world_id, server_id, host, port, expires_at } = location;
        return Ok(Json(json!({ "placement": {
            "state": "loaded",
            "world_id": world_id,
            "server_id": server_id,
            "host": host,
            "port": port,
            "expires_at": expires_at,
        } })));
    }
    let suggested = pick_instance(registry::list(&app.db, now).await?, now);
    Ok(Json(json!({ "placement": { "state": "unloaded", "suggested": suggested } })))
}

async fn issue_ticket(State(app): State<AppState>, body: JsonBody) -> Result<Response> {
    let mut fields = body.fields();
    let account = AccountKey {
        account_type: account_type(fields.text("account_type")).required(),
        account_uuid: uuid(fields.text("account_uuid")).required(),
    };
    let transfer = Transfer { account, world_id: uuid(fields.text("world_id")).required() };
    let target_server_id = uuid(fields.text("target_server_id")).required();
    fields.strict();
    fields.finish()?;

    require_world(&app.db, &transfer.world_id).await?;
    let ticket = tickets::issue(&app.db, &transfer, &target_server_id, app.now()).await?;
    let ticket = ticket.ok_or_else(no_such_instance)?;
    Ok((StatusCode::CREATED, Json(json!({ "transfer": ticket }))).into_response())
}

async fn consume_ticket(State(app): State<AppState>, body: JsonBody) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let ticket = fields.text("ticket").matches(&TICKET, "Not a ticket.").required();
    let server_id = uuid(fields.text("server_id")).required();
    fields.strict();
    fields.finish()?;

    let transfer = tickets::consume(&app.db, &ticket, &server_id, app.now()).await?.ok_or_else(|| {
        Error::not_found("ticket_invalid", "This ticket is unknown, used, expired, or for another instance.")
    })?;
    Ok(Json(json!({ "transfer": transfer })))
}

fn no_such_instance() -> Error {
    Error::not_found("instance_not_found", "No such instance.")
}
