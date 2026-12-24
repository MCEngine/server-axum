//! The routes of world bundles. They stream: a bundle is never held in memory.

use std::io;

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::HeaderMap;
use axum::http::header::{CONTENT_LENGTH, CONTENT_TYPE};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, put};
use axum::{Json, Router};
use futures_util::{StreamExt, TryStreamExt};
use serde_json::{Value, json};

use super::repository::{self, Bundle, Replaced};
use crate::error::{Error, Result};
use crate::modules::central::CONTENT_SHA256_HEADER;
use crate::modules::central::mcrealm::instances::leases;
use crate::modules::central::universe::PathNames;
use crate::state::AppState;
use crate::storage::{StorageError, StoredObject};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/worlds/{worldId}/bundle", get(download))
        .route("/worlds/{worldId}/bundle/info", get(info))
        .route("/worlds/{worldId}/bundle/{serverId}", put(upload))
}

async fn current(app: &AppState, path: &PathNames) -> Result<Bundle> {
    let bundle = repository::current(&app.db, &path.uuid("worldId")?).await?;
    bundle.ok_or_else(|| Error::not_found("bundle_not_found", "This world has no uploaded bundle."))
}

async fn info(State(app): State<AppState>, path: PathNames) -> Result<Json<Value>> {
    let bundle = current(&app, &path).await?;
    Ok(Json(json!({ "bundle": {
        "world_id": bundle.world_id,
        "size_bytes": bundle.size_bytes,
        "sha256": bundle.sha256,
        "uploaded_by": bundle.uploaded_by,
        "updated_at": bundle.updated_at,
    } })))
}

async fn download(State(app): State<AppState>, path: PathNames) -> Result<Response> {
    let bundle = current(&app, &path).await?;
    let bytes = app.storage.open(&bundle.storage_key).await?;
    let headers = [
        (CONTENT_TYPE.as_str(), "application/zip".to_owned()),
        (CONTENT_LENGTH.as_str(), bundle.size_bytes.to_string()),
        (CONTENT_SHA256_HEADER, bundle.sha256),
    ];
    Ok((headers, Body::from_stream(bytes)).into_response())
}

/// Stores the bundle of the instance that holds the lease of the world.
async fn upload(State(app): State<AppState>, path: PathNames, request: Request) -> Result<Json<Value>> {
    let (world_id, server_id) = (path.uuid("worldId")?, path.uuid("serverId")?);
    let declared = declared_sha256(request.headers())?;
    let holder = leases::locate(&app.db, &world_id, app.now()).await?;
    if holder.is_none_or(|holder| holder.server_id != server_id) {
        return Err(lease_not_held());
    }

    let stored = store(&app, request.into_body()).await?;
    if stored.sha256 != declared {
        app.storage.delete(&stored.key).await?;
        return Err(Error::bad_request("checksum_mismatch", "The body does not match its declared SHA-256."));
    }
    // An upload takes minutes, so the lease is asked for again.
    match repository::replace(&app.db, &world_id, &server_id, &stored, app.now()).await? {
        Replaced::Yes(before) => delete_replaced(&app, before).await,
        Replaced::LeaseLost => {
            app.storage.delete(&stored.key).await?;
            return Err(lease_not_held());
        }
    }
    Ok(Json(json!({ "bundle": {
        "world_id": world_id,
        "size_bytes": stored.size_bytes,
        "sha256": stored.sha256,
        "uploaded_by": server_id,
    } })))
}

/// The hash an upload declares, which its signature covers.
fn declared_sha256(headers: &HeaderMap) -> Result<String> {
    let header = |name: &str| headers.get(name).and_then(|value| value.to_str().ok()).unwrap_or_default();
    let content_type = header(CONTENT_TYPE.as_str()).split(';').next().unwrap_or_default().trim();
    if !["application/zip", "application/octet-stream"].contains(&content_type) {
        return Err(Error::bad_request("invalid_content_type", "Upload a bundle as application/zip."));
    }
    let declared = header(CONTENT_SHA256_HEADER);
    let is_digest = declared.len() == 64 && declared.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    if !is_digest {
        let message = format!("Send the body's SHA-256 in {CONTENT_SHA256_HEADER}.");
        return Err(Error::bad_request("content_sha256_required", message));
    }
    Ok(declared.to_owned())
}

async fn store(app: &AppState, body: Body) -> Result<StoredObject> {
    let bytes = body.into_data_stream().map_err(io::Error::other).boxed();
    app.storage.put_stream(bytes, app.config.central_world_bundle_max_bytes).await.map_err(|error| match error {
        StorageError::TooLarge { max_bytes } => {
            Error::payload_too_large("bundle_too_large", "The world bundle is larger than the server accepts.")
                .with(json!({ "max_bytes": max_bytes }))
        }
        error => error.into(),
    })
}

/// The new bundle is already in place, so one that stays behind only costs its space.
async fn delete_replaced(app: &AppState, key: Option<String>) {
    let Some(key) = key else { return };
    if let Err(error) = app.storage.delete(&key).await {
        let cause = Error::from(error).to_string();
        app.logger.warn("a replaced world bundle was not deleted", json!({ "key": key, "error": cause }));
    }
}

fn lease_not_held() -> Error {
    Error::conflict("lease_not_held", "Only the instance holding this world's lease uploads its bundle.")
}
