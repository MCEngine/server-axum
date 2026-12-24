//! The routes under `/api/v1/fleet`.

use std::sync::LazyLock;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use regex::Regex;
use serde_json::{Value, json};

use super::repository::{InstalledPlugin, ServerPatch, ServerRecord};
use super::service::{FleetService, ReportedPlugin};
use crate::error::{Error, Result};
use crate::http::{Fields, JsonBody, Params, RequestContext, Validated};
use crate::modules::audit::{AuditEntry, AuditService, FleetAction, FleetEntry, SubjectType};
use crate::modules::auth::{Actor, AnyActor, Scope, Session};
use crate::state::AppState;

const PLATFORMS: &[&str] = &["spigot", "paper", "folia"];
const STATES: &[&str] = &["installed", "pending_update", "pending_delete", "failed"];

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/fleet/servers", get(list).post(register))
        .route("/fleet/servers/{id}", get(read).patch(change).delete(remove))
        .route("/fleet/servers/{id}/plugins", post(report))
        .route("/fleet/servers/{id}/plugins/{plugin_id}", put(set_desired_version).delete(mark_for_deletion))
        .route("/fleet/servers/{id}/desired", get(desired))
        .route("/fleet/servers/{id}/events", post(record_outcome))
}

fn name(field: Validated<'_, String>) -> Validated<'_, String> {
    field.trim().min(1).max(64)
}

fn server_url(field: Validated<'_, String>) -> Validated<'_, String> {
    field.url().max(2048)
}

fn plugin_id(field: Validated<'_, String>) -> Validated<'_, String> {
    field.trim().min(1).max(64)
}

async fn register(
    State(fleet): State<FleetService>,
    State(audit): State<AuditService>,
    AnyActor(actor): AnyActor,
    context: RequestContext,
    body: JsonBody,
) -> Result<Response> {
    actor.require_scope(Scope::FleetWrite)?;
    let mut fields = body.fields();
    let name = name(fields.text("name")).required();
    let server_url = server_url(fields.text("serverUrl")).nullish();
    fields.finish()?;

    let (server, server_key) = fleet.register(&actor.account_id, name, server_url).await?;
    record_event(&audit, &actor, "server.registered", &server.id, json!({ "name": server.name }), context).await;
    // The only answer with the key of a server.
    let mut view = public_server(&server);
    view["server_key"] = json!(server_key);
    Ok((StatusCode::CREATED, Json(view)).into_response())
}

async fn list(State(fleet): State<FleetService>, Session(actor): Session) -> Result<Json<Value>> {
    let servers = fleet.list_servers(&actor.account_id).await?;
    Ok(Json(json!({ "data": servers.iter().map(public_server).collect::<Vec<_>>() })))
}

async fn read(
    State(fleet): State<FleetService>,
    Session(actor): Session,
    Params(id): Params<String>,
) -> Result<Json<Value>> {
    let server = fleet.require_server(&id, &actor.account_id).await?;
    let plugins = fleet.list_plugins(&server.id).await?;
    let mut view = public_server(&server);
    view["plugins"] = plugins.iter().map(public_plugin).collect();
    Ok(Json(view))
}

async fn change(
    State(fleet): State<FleetService>,
    Session(actor): Session,
    Params(id): Params<String>,
    body: JsonBody,
) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let patch = ServerPatch {
        name: name(fields.text("name")).optional(),
        server_url: server_url(fields.text("serverUrl")).patch(),
        ..ServerPatch::default()
    };
    fields.finish()?;
    Ok(Json(public_server(&fleet.change_server(&id, &actor.account_id, patch).await?)))
}

async fn remove(
    State(fleet): State<FleetService>,
    Session(actor): Session,
    Params(id): Params<String>,
) -> Result<StatusCode> {
    fleet.remove_server(&id, &actor.account_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// A server reports everything it has installed.
async fn report(
    State(fleet): State<FleetService>,
    State(audit): State<AuditService>,
    AnyActor(actor): AnyActor,
    Params(id): Params<String>,
    body: JsonBody,
) -> Result<StatusCode> {
    actor.require_scope(Scope::FleetWrite)?;
    let server = fleet.require_server(&id, &actor.account_id).await?;
    let mut fields = body.fields();
    let facts = ServerPatch {
        platform: fields.choice("platform", PLATFORMS).optional(),
        mc_version: fields.text("mcVersion").trim().max(32).optional(),
        agent_version: fields.text("agentVersion").trim().max(32).optional(),
        ..ServerPatch::default()
    };
    let plugins =
        fields.field("plugins").list().max(2000).each(|plugin| plugin.object(reported_plugin).required()).required();
    fields.finish()?;

    let reported = plugins.len();
    fleet.report_inventory(&server.id, facts, plugins).await?;
    record_activity(&audit, &server.id, FleetAction::VersionCheck, json!({ "reported": reported })).await;
    Ok(StatusCode::NO_CONTENT)
}

fn reported_plugin(fields: &mut Fields<'_>) -> ReportedPlugin {
    static SHA256: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[0-9a-f]{64}$").expect("a valid pattern"));
    ReportedPlugin {
        plugin_id: plugin_id(fields.text("pluginId")).required(),
        version: fields.text("version").trim().max(64).nullable(),
        sha256: fields.text("sha256").matches(&SHA256, "Invalid").nullish(),
        product_id: fields.text("productId").max(64).nullish(),
    }
}

async fn set_desired_version(
    State(fleet): State<FleetService>,
    State(audit): State<AuditService>,
    Session(actor): Session,
    Params((id, plugin_id)): Params<(String, String)>,
    context: RequestContext,
    body: JsonBody,
) -> Result<StatusCode> {
    let server = fleet.require_server(&id, &actor.account_id).await?;
    let mut fields = body.fields();
    let version = fields.text("version").trim().max(64).nullable();
    let product = fields.text("product").min(1).max(64).nullable();
    fields.finish()?;
    if version.is_some() && product.is_none() {
        return Err(Error::bad_request(
            "product_required",
            "Name the product this plugin comes from, so the server knows what to download.",
        ));
    }

    let metadata = json!({ "plugin_id": plugin_id, "version": version });
    fleet.set_desired_version(&server, &plugin_id, version, product.as_deref()).await?;
    record_event(&audit, &actor, "server.desired_version_set", &server.id, metadata, context).await;
    Ok(StatusCode::NO_CONTENT)
}

async fn mark_for_deletion(
    State(fleet): State<FleetService>,
    State(audit): State<AuditService>,
    Session(actor): Session,
    Params((id, plugin_id)): Params<(String, String)>,
    context: RequestContext,
) -> Result<StatusCode> {
    let server = fleet.require_server(&id, &actor.account_id).await?;
    fleet.mark_for_deletion(&server.id, &plugin_id).await?;
    let metadata = json!({ "plugin_id": plugin_id });
    record_event(&audit, &actor, "server.plugin_marked_for_deletion", &server.id, metadata, context).await;
    Ok(StatusCode::NO_CONTENT)
}

/// The one route the plugin polls.
async fn desired(
    State(fleet): State<FleetService>,
    AnyActor(actor): AnyActor,
    Params(id): Params<String>,
) -> Result<Json<Value>> {
    actor.require_scope(Scope::FleetRead)?;
    let server = fleet.require_server(&id, &actor.account_id).await?;
    Ok(Json(fleet.desired_state(&server).await?))
}

async fn record_outcome(
    State(fleet): State<FleetService>,
    State(audit): State<AuditService>,
    AnyActor(actor): AnyActor,
    Params(id): Params<String>,
    body: JsonBody,
) -> Result<StatusCode> {
    actor.require_scope(Scope::FleetWrite)?;
    let server = fleet.require_server(&id, &actor.account_id).await?;
    let mut fields = body.fields();
    let plugin_id = plugin_id(fields.text("pluginId")).required();
    let state = fields.choice("state", STATES).required();
    let error = fields.text("error").max(2048).nullish();
    fields.finish()?;

    fleet.report_outcome(&server.id, &plugin_id, state, error.as_deref()).await?;
    let action = match state {
        "failed" => FleetAction::Failed,
        "pending_delete" => FleetAction::Delete,
        _ => FleetAction::Install,
    };
    let detail = json!({ "plugin_id": plugin_id, "state": state, "error": error });
    record_activity(&audit, &server.id, action, detail).await;
    Ok(StatusCode::NO_CONTENT)
}

/// A server as its owner sees it. An empty field is left out.
fn public_server(server: &ServerRecord) -> Value {
    let mut view = json!({ "id": server.id, "name": server.name, "created_at": server.created_at });
    for (name, value) in [
        ("server_url", &server.server_url),
        ("platform", &server.platform),
        ("mc_version", &server.mc_version),
        ("agent_version", &server.agent_version),
    ] {
        if let Some(value) = value {
            view[name] = json!(value);
        }
    }
    if let Some(last_seen_at) = server.last_seen_at {
        view["last_seen_at"] = json!(last_seen_at);
    }
    view
}

/// A plugin, and whether it differs from what it should be.
fn public_plugin(plugin: &InstalledPlugin) -> Value {
    let mut view = json!({
        "plugin_id": plugin.plugin_id,
        "state": plugin.state,
        "installed_version": plugin.installed_version,
        "desired_version": plugin.desired_version,
        "drifted": plugin.desired_version.is_some() && plugin.desired_version != plugin.installed_version,
    });
    for (name, value) in [("product_id", &plugin.product_id), ("last_error", &plugin.last_error)] {
        if let Some(value) = value {
            view[name] = json!(value);
        }
    }
    view
}

/// Records what a person did with a server.
async fn record_event(
    audit: &AuditService,
    actor: &Actor,
    action: &str,
    server_id: &str,
    metadata: Value,
    context: RequestContext,
) {
    let entry = AuditEntry {
        actor: Some(actor),
        subject: (SubjectType::Server, server_id),
        action,
        metadata: Some(metadata),
        ip: context.ip,
    };
    audit.record(entry).await;
}

/// Records what a server did.
async fn record_activity(audit: &AuditService, server_id: &str, action: FleetAction, detail: Value) {
    let entry =
        FleetEntry { server_id, action, product_id: None, version_id: None, detail: Some(detail), bytes_sent: None };
    audit.record_fleet(entry).await;
}
