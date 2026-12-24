//! The routes under `/api/v1/sources`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Json, Router};

use super::references::SOURCE_TYPES;
use super::service::{Artifact, Mirrors, Reference, SourceService};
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
        .layer(Extension(Mirrors::default()))
}

async fn resolve(
    State(sources): State<SourceService>,
    State(fleet): State<FleetService>,
    Extension(mirrors): Extension<Mirrors>,
    AnyActor(actor): AnyActor,
    body: JsonBody,
) -> Result<(StatusCode, Json<Artifact>)> {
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
    Ok((StatusCode::CREATED, Json(sources.mirror(reference, &mirrors).await?)))
}

async fn read(
    Extension(mirrors): Extension<Mirrors>,
    AnyActor(actor): AnyActor,
    Params(id): Params<String>,
) -> Result<Json<Artifact>> {
    actor.require_scope(Scope::ArtifactRead)?;
    Ok(Json(mirrors.require(&id)?.artifact))
}

/// Streams a mirrored jar with the headers of a catalogue download, so a server checks both
/// the same way.
async fn download(
    State(app): State<AppState>,
    Extension(mirrors): Extension<Mirrors>,
    AnyActor(actor): AnyActor,
    Params(id): Params<String>,
) -> Result<Response> {
    actor.require_scope(Scope::ArtifactRead)?;
    let mirror = mirrors.require(&id)?;
    let bytes = app.storage.open(&mirror.storage_key).await?;
    let Artifact { file_name, size_bytes, sha256, .. } = &mirror.artifact;
    jar_response(file_name, *size_bytes, sha256, bytes)
}
