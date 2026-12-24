//! The routes that read the audit log and the fleet log.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};

use super::service::{AuditRow, AuditService, FleetRow, Trail};
use crate::error::{Error, Result};
use crate::http::{Params, Query};
use crate::modules::auth::Session;
use crate::modules::identity::{IdentityService, OrgRole};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/orgs/{handle}/audit", get(of_org))
        .route("/me/audit", get(own))
        .route("/fleet/servers/{id}/events", get(of_server))
}

struct Page {
    limit: i64,
    cursor: Option<String>,
}

impl Page {
    fn of(query: &Query) -> Result<Self> {
        let mut fields = query.fields();
        let page = Self {
            limit: fields.query_int("limit").min(1).max(100).default(25),
            cursor: fields.text("cursor").max(64).optional(),
        };
        fields.finish()?;
        Ok(page)
    }

    /// The rows, and where the next page starts. Only a full page can have another one
    /// behind it.
    fn answer<T>(&self, rows: &[T], id: fn(&T) -> &str, view: fn(&T) -> Result<Value>) -> Result<Json<Value>> {
        let next = rows.last().filter(|_| rows.len() as i64 == self.limit).map(id);
        let data = rows.iter().map(view).collect::<Result<Vec<_>>>()?;
        Ok(Json(json!({ "data": data, "next_cursor": next })))
    }
}

/// What happened to an organization, for its admins.
async fn of_org(
    State(audit): State<AuditService>,
    State(identity): State<IdentityService>,
    Session(actor): Session,
    Params(handle): Params<String>,
    query: Query,
) -> Result<Json<Value>> {
    let org = identity.by_handle(&handle).await?;
    identity.require_role(&org.id, &actor.account_id, OrgRole::Admin).await?;
    let page = Page::of(&query)?;
    let rows = audit.read(Trail::Org(&org.id), page.limit, page.cursor.as_deref()).await?;
    page.answer(&rows, |row| &row.id, audit_view)
}

/// What the caller did, across every subject.
async fn own(State(audit): State<AuditService>, Session(actor): Session, query: Query) -> Result<Json<Value>> {
    let page = Page::of(&query)?;
    let rows = audit.read(Trail::Actor(&actor.account_id), page.limit, page.cursor.as_deref()).await?;
    page.answer(&rows, |row| &row.id, audit_view)
}

/// What a Minecraft server did, for its owner.
async fn of_server(
    State(audit): State<AuditService>,
    Session(actor): Session,
    Params(id): Params<String>,
    query: Query,
) -> Result<Json<Value>> {
    if !audit.owns_server(&actor.account_id, &id).await? {
        return Err(Error::not_found("server_not_found", "No such server."));
    }
    let page = Page::of(&query)?;
    let rows = audit.read_fleet(&id, page.limit, page.cursor.as_deref()).await?;
    page.answer(&rows, |row| &row.id, fleet_view)
}

fn audit_view(row: &AuditRow) -> Result<Value> {
    let actor = match (&row.actor_token_id, &row.actor_account_id) {
        (Some(_), _) => "token",
        (None, Some(_)) => "user",
        (None, None) => "system",
    };
    let mut view = json!({
        "id": row.id,
        "action": row.action,
        "subject_type": row.subject_type,
        "subject_id": row.subject_id,
        "created_at": row.created_at,
        "actor": actor,
    });
    if let Some(id) = &row.actor_account_id {
        view["actor_account_id"] = json!(id);
    }
    if let Some(id) = &row.actor_token_id {
        view["actor_token_id"] = json!(id);
    }
    if let Some(metadata) = &row.metadata {
        view["metadata"] = stored_json(metadata)?;
    }
    Ok(view)
}

fn fleet_view(row: &FleetRow) -> Result<Value> {
    let mut view = json!({ "id": row.id, "action": row.action, "created_at": row.created_at });
    if let Some(id) = &row.product_id {
        view["product_id"] = json!(id);
    }
    if let Some(bytes) = row.bytes_sent {
        view["bytes_sent"] = json!(bytes);
    }
    if let Some(detail) = &row.detail {
        view["detail"] = stored_json(detail)?;
    }
    Ok(view)
}

fn stored_json(text: &str) -> Result<Value> {
    serde_json::from_str(text).map_err(Error::internal)
}
