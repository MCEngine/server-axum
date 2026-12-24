//! Fetching an artifact from another site and keeping a copy of it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use axum::extract::FromRef;
use bytes::{Bytes, BytesMut};
use futures_util::TryStreamExt;
use serde::Serialize;
use serde_json::json;

use super::references::locate;
use crate::db::insert;
use crate::error::{Error, Result};
use crate::modules::product::{inspect_jar, safe_file_name};
use crate::state::AppState;
use crate::util::ids::ulid;
use crate::util::net::{FetchError, Fetched, fetch_public};

/// The most of anything that is mirrored, whatever an organization may upload.
const MAX_MIRROR_BYTES: u64 = 134_217_728;

/// What a caller wants to have mirrored.
pub struct Reference {
    pub source_type: &'static str,
    pub source_ref: String,
    pub kind: &'static str,
    pub server_id: Option<String>,
}

/// A mirrored artifact, as a caller sees it.
#[derive(Clone, Serialize)]
pub struct Artifact {
    pub id: String,
    pub source_type: &'static str,
    pub source_ref: String,
    pub file_name: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub download_url: String,
}

#[derive(Clone)]
pub struct Mirror {
    pub storage_key: String,
    pub artifact: Artifact,
}

/// What this process mirrored.
///
/// shortcut: lost at a restart and not shared between instances, until `external_sources`
/// has columns for the stored file.
#[derive(Clone, Default)]
pub struct Mirrors(Arc<Mutex<HashMap<String, Mirror>>>);

impl Mirrors {
    fn add(&self, mirror: Mirror) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).insert(mirror.artifact.id.clone(), mirror);
    }

    pub fn require(&self, id: &str) -> Result<Mirror> {
        let mirror = self.0.lock().unwrap_or_else(PoisonError::into_inner).get(id).cloned();
        mirror.ok_or_else(|| Error::not_found("source_not_found", "No such mirrored artifact."))
    }
}

#[derive(Clone)]
pub struct SourceService(AppState);

impl FromRef<AppState> for SourceService {
    fn from_ref(app: &AppState) -> Self {
        Self(app.clone())
    }
}

fn unreachable(reason: &str) -> Error {
    Error::bad_request("source_unreachable", "That source could not be fetched.").with(json!({ "reason": reason }))
}

impl SourceService {
    /// Fetches an artifact and stores it. It passes the same checks as an upload: a jar is
    /// not more trustworthy for coming from a well-known host.
    pub async fn mirror(&self, reference: Reference, mirrors: &Mirrors) -> Result<Artifact> {
        let location = locate(reference.source_type, &reference.source_ref)?;
        let fetched = fetch_public(&location.url, &*self.0.internet).await.map_err(|error| match error {
            FetchError::Unsafe(reason) => Error::bad_request("unsafe_source_url", reason.0),
            FetchError::Unreachable(reason) => unreachable(&reason),
        })?;
        let bytes = read(fetched, MAX_MIRROR_BYTES).await?;
        inspect_jar(&bytes, reference.kind)?;

        let id = ulid();
        self.record(&id, &reference).await?;
        let stored = self.0.storage.put(bytes).await?;
        let artifact = Artifact {
            source_type: reference.source_type,
            source_ref: reference.source_ref,
            file_name: safe_file_name(&location.file_name),
            size_bytes: i64::try_from(stored.size_bytes).map_err(Error::internal)?,
            sha256: stored.sha256,
            download_url: format!("/api/v1/sources/{id}/download"),
            id,
        };
        mirrors.add(Mirror { storage_key: stored.key, artifact: artifact.clone() });
        Ok(artifact)
    }

    async fn record(&self, id: &str, reference: &Reference) -> Result<()> {
        let row = insert("external_sources")
            .set("id", id)
            .set("server_id", reference.server_id.as_deref())
            .set("source_type", reference.source_type)
            .set("source_ref", &reference.source_ref)
            .set("created_at", self.0.now());
        Ok(self.0.db.execute(row).await.map(drop)?)
    }
}

/// The body of a good answer. The declared length is looked at first, and what arrives is
/// counted, because a source may lie about it.
async fn read(mut fetched: Fetched, max_bytes: u64) -> Result<Bytes> {
    let too_large = || {
        Error::payload_too_large("source_too_large", "That artifact is larger than the limit.")
            .with(json!({ "limit": max_bytes }))
    };
    let status = fetched.status;
    if !(200..300).contains(&status) {
        return Err(Error::bad_request("source_unreachable", format!("That source answered {status}."))
            .with(json!({ "status": status })));
    }
    if fetched.content_length.is_some_and(|declared| declared > max_bytes) {
        return Err(too_large());
    }
    let mut bytes = BytesMut::new();
    while let Some(chunk) = fetched.body.try_next().await.map_err(|error| unreachable(&error.to_string()))? {
        if (bytes.len() + chunk.len()) as u64 > max_bytes {
            return Err(too_large());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes.freeze())
}

#[cfg(test)]
mod tests {
    use futures_util::{StreamExt, stream};

    use super::*;

    fn answer(status: u16, declared: Option<u64>, body: &'static str) -> Fetched {
        let body = stream::iter([Ok(Bytes::from(body))]).boxed();
        Fetched { status, location: None, content_length: declared, body }
    }

    #[tokio::test]
    async fn counts_what_arrives_whatever_was_declared() {
        assert_eq!(read(answer(200, None, "12345"), 5).await.unwrap(), "12345");
        for lie in [answer(200, Some(1), "123456"), answer(200, None, "123456"), answer(200, Some(6), "")] {
            assert_eq!(read(lie, 5).await.unwrap_err().code(), Some("source_too_large"));
        }
        assert_eq!(read(answer(404, None, ""), 5).await.unwrap_err().to_string(), "That source answered 404.");
    }

    #[tokio::test]
    async fn blames_the_source_for_a_body_that_breaks_off() {
        let body = stream::iter([Ok(Bytes::from("123")), Err(std::io::Error::other("reset"))]).boxed();
        let broken = Fetched { status: 200, location: None, content_length: Some(5), body };
        assert_eq!(read(broken, 5).await.unwrap_err().code(), Some("source_unreachable"));
    }
}
