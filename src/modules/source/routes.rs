//! The routes under `/api/v1/sources`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use serde_json::{Value, json};

use super::references::SOURCE_TYPES;
use super::repository::MirrorRecord;
use super::service::{Reference, SourceService};
use super::slots::MirrorSlots;
use crate::error::Result;
use crate::http::{JsonBody, Params};
use crate::modules::auth::{AnyActor, Scope};
use crate::modules::fleet::FleetService;
use crate::modules::product::{KINDS, jar_response};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/sources/resolve", post(resolve))
        .route("/sources/{id}", get(read))
        .route("/sources/{id}/download", get(download))
        .layer(Extension(MirrorSlots::default()))
}

async fn resolve(
    State(sources): State<SourceService>,
    State(fleet): State<FleetService>,
    Extension(slots): Extension<MirrorSlots>,
    AnyActor(actor): AnyActor,
    body: JsonBody,
) -> Result<(StatusCode, Json<Value>)> {
    actor.require_scope(Scope::ArtifactRead)?;
    let mut fields = body.fields();
    let reference = Reference {
        source_type: fields.choice("sourceType", SOURCE_TYPES).required(),
        source_ref: fields.text("sourceRef").trim().min(1).max(2048).required(),
        kind: fields.choice("kind", KINDS).default("bukkit_plugin"),
        server_id: fields.text("serverId").max(64).nullish(),
    };
    fields.finish()?;
    if let Some(server_id) = &reference.server_id {
        fleet.require_server(server_id, &actor.account_id).await?;
    }
    let _slot = slots.take(&actor.account_id)?;
    Ok((StatusCode::CREATED, Json(view(&sources.mirror(reference, &actor.account_id).await?))))
}

async fn read(
    State(sources): State<SourceService>,
    AnyActor(actor): AnyActor,
    Params(id): Params<String>,
) -> Result<Json<Value>> {
    actor.require_scope(Scope::ArtifactRead)?;
    Ok(Json(view(&sources.require(&id).await?)))
}

/// Streams a mirrored jar with the headers of a catalogue download, so a server checks both
/// the same way.
async fn download(
    State(app): State<AppState>,
    State(sources): State<SourceService>,
    AnyActor(actor): AnyActor,
    Params(id): Params<String>,
) -> Result<Response> {
    actor.require_scope(Scope::ArtifactRead)?;
    let mirror = sources.require(&id).await?;
    let bytes = app.storage.open(&mirror.storage_key).await?;
    jar_response(&mirror.file_name, mirror.size_bytes, &mirror.sha256, bytes)
}

fn view(mirror: &MirrorRecord) -> Value {
    json!({
        "id": mirror.id,
        "source_type": mirror.source_type,
        "source_ref": mirror.source_ref,
        "file_name": mirror.file_name,
        "size_bytes": mirror.size_bytes,
        "sha256": mirror.sha256,
        "download_url": format!("/api/v1/sources/{}/download", mirror.id),
    })
}
