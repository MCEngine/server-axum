//! What others see of a product, a version and a jar.

use axum::body::Body;
use axum::http::HeaderValue;
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_TYPE};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};

use super::repository::{ProductRecord, VersionRecord};
use super::service::Contents;
use crate::error::{Error, Result};
use crate::storage::ByteStream;

pub const JAR_TYPE: &str = "application/java-archive";

/// A product as anybody who may see it does. An empty field is left out, so an absent key
/// means absent.
pub fn public_product(product: &ProductRecord) -> Value {
    let mut view = json!({
        "id": product.id,
        "slug": product.slug,
        "name": product.name,
        "summary": product.summary,
        "kind": product.kind,
        "visibility": product.visibility,
        "owner_org_id": product.owner_org_id,
        "downloads_count": product.downloads_count,
        "created_at": product.created_at,
        "updated_at": product.updated_at,
    });
    for (name, value) in [
        ("description", &product.description),
        ("repo_url", &product.repo_url),
        ("homepage_url", &product.homepage_url),
        ("license", &product.license),
    ] {
        if let Some(value) = value {
            view[name] = json!(value);
        }
    }
    view
}

pub fn public_version(version: &VersionRecord, contents: &Contents) -> Value {
    let runs_on = contents.compatibility.get(&version.id).into_iter().flatten().map(|compatibility| {
        json!({ "platform": compatibility.platform, "minecraft_version": compatibility.minecraft_version })
    });
    let mut view = json!({
        "version": version.version,
        "channel": version.channel,
        "is_latest": version.is_latest,
        "published_at": version.published_at,
        "compatibility": runs_on.collect::<Vec<_>>(),
    });
    if let Some(changelog) = &version.changelog {
        view["changelog"] = json!(changelog);
    }
    if let Some(file) = contents.files.get(&version.id) {
        view["file"] = json!({ "name": file.file_name, "size_bytes": file.size_bytes, "sha256": file.sha256 });
    }
    view
}

/// A download. The checksum and the size are in the headers, so a server that streams the
/// jar to its disk can check it without a second request. The name must be a safe one.
pub fn jar_response(file_name: &str, size_bytes: i64, sha256: &str, bytes: ByteStream) -> Result<Response> {
    // From bytes, because a name may hold characters a header text may not.
    let disposition = HeaderValue::from_bytes(format!("attachment; filename=\"{file_name}\"").as_bytes());
    let mut response = Body::from_stream(bytes).into_response();
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(JAR_TYPE));
    headers.insert(CONTENT_LENGTH, size_bytes.into());
    headers.insert("x-artifact-sha256", HeaderValue::from_str(sha256).map_err(Error::internal)?);
    headers.insert("x-artifact-size", size_bytes.into());
    headers.insert(CONTENT_DISPOSITION, disposition.map_err(Error::internal)?);
    Ok(response)
}
