//! The routes under `/api/v1/products`.

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, put};
use axum::{Json, Router};
use serde_json::{Map, Value, json};

use super::repository::{NewProduct, ProductPatch, ProductRecord, VersionRecord};
use super::service::{ProductService, Upload};
use super::validation::{self, KINDS, VISIBILITIES};
use super::view::{jar_response, public_product, public_version};
use crate::error::{Error, Result};
use crate::http::{Fields, JsonBody, Multipart, Params, Query, RequestContext, json_field, read_multipart};
use crate::modules::audit::{AuditEntry, AuditService, FleetAction, FleetEntry, SubjectType};
use crate::modules::auth::{Actor, AnyActor, MaybeActor, Scope, Session};
use crate::modules::fleet::FleetService;
use crate::modules::identity::{IdentityService, OrgRole};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/products", get(search).post(create))
        .route("/products/{id}", get(read).patch(change).delete(remove))
        .route("/products/{id}/slug", put(change_slug))
        .route("/products/{id}/versions", get(list_versions))
        // `latest` is no route of its own, because it would hide the other methods here.
        .route("/products/{id}/versions/{version}", get(read_version).put(publish).delete(delete_version))
        .route("/products/{id}/versions/{version}/download", get(download))
}

async fn search(State(products): State<ProductService>, query: Query) -> Result<Json<Value>> {
    let mut fields = query.fields();
    let kind = fields.choice("kind", KINDS).optional();
    let limit = fields.query_int("limit").min(1).max(100).default(25);
    let cursor = fields.text("cursor").max(64).optional();
    fields.finish()?;

    let found = products.search(kind, limit, cursor.as_deref()).await?;
    let data: Vec<Value> = found.iter().map(public_product).collect();
    // Only a full page can have another one behind it.
    let next = found.last().filter(|_| found.len() as i64 == limit).map(|product| &product.id);
    Ok(Json(json!({ "data": data, "next_cursor": next })))
}

async fn create(
    State(products): State<ProductService>,
    State(identity): State<IdentityService>,
    State(audit): State<AuditService>,
    AnyActor(actor): AnyActor,
    context: RequestContext,
    body: JsonBody,
) -> Result<Response> {
    actor.require_scope(Scope::ProductWrite)?;
    let mut fields = body.fields();
    let slug = validation::slug(fields.text("slug")).required();
    let org_handle = fields.text("orgHandle").min(1).max(39).required();
    let mut new = NewProduct {
        slug,
        owner_org_id: String::new(),
        name: fields.text("name").trim().min(1).max(128).required(),
        summary: fields.text("summary").trim().min(1).max(256).required(),
        description: fields.text("description").max(65536).optional(),
        kind: fields.choice("kind", KINDS).required(),
        repo_url: fields.text("repoUrl").url().max(2048).nullish(),
        homepage_url: fields.text("homepageUrl").url().max(2048).nullish(),
        license: fields.text("license").max(64).nullish(),
        visibility: fields.choice("visibility", VISIBILITIES).default("public"),
    };
    fields.finish()?;

    // Only an organization has members, so a user account never owns a product.
    let org = identity.by_handle(&org_handle).await?;
    identity.require_role(&org.id, &actor.account_id, OrgRole::Maintainer).await?;
    new.owner_org_id = org.id;
    let product = products.create(new).await?;
    let metadata = json!({ "product_id": product.id, "slug": product.slug });
    record_event(&audit, &actor, "product.created", &product, metadata, context).await;
    Ok((StatusCode::CREATED, Json(public_product(&product))).into_response())
}

async fn read(
    State(products): State<ProductService>,
    MaybeActor(actor): MaybeActor,
    Params(id): Params<String>,
) -> Result<Json<Value>> {
    let product = products.visible(&id, account_of(&actor)).await?;
    products.assert_readable(&product, actor.as_ref())?;
    Ok(Json(public_product(&product)))
}

async fn change(
    State(products): State<ProductService>,
    State(identity): State<IdentityService>,
    Session(actor): Session,
    Params(id): Params<String>,
    body: JsonBody,
) -> Result<Json<Value>> {
    let product = products.visible(&id, Some(&actor.account_id)).await?;
    identity.require_role(&product.owner_org_id, &actor.account_id, OrgRole::Maintainer).await?;
    let mut fields = body.fields();
    let patch = ProductPatch {
        name: fields.text("name").trim().min(1).max(128).optional(),
        summary: fields.text("summary").trim().min(1).max(256).optional(),
        description: fields.text("description").max(65536).patch(),
        repo_url: fields.text("repoUrl").url().max(2048).patch(),
        homepage_url: fields.text("homepageUrl").url().max(2048).patch(),
        license: fields.text("license").max(64).patch(),
        visibility: fields.choice("visibility", VISIBILITIES).optional(),
    };
    fields.strict();
    fields.finish()?;
    Ok(Json(public_product(&products.change(&product.id, patch).await?)))
}

async fn change_slug(
    State(products): State<ProductService>,
    State(identity): State<IdentityService>,
    State(audit): State<AuditService>,
    Session(actor): Session,
    Params(id): Params<String>,
    context: RequestContext,
    body: JsonBody,
) -> Result<Json<Value>> {
    let product = products.visible(&id, Some(&actor.account_id)).await?;
    identity.require_role(&product.owner_org_id, &actor.account_id, OrgRole::Admin).await?;
    let mut fields = body.fields();
    let slug = validation::slug(fields.text("slug")).required();
    fields.finish()?;

    let metadata = json!({ "product_id": product.id, "from": product.slug, "to": slug });
    let renamed = products.change_slug(product, &slug).await?;
    record_event(&audit, &actor, "product.slug_changed", &renamed, metadata, context).await;
    Ok(Json(public_product(&renamed)))
}

async fn remove(
    State(products): State<ProductService>,
    State(identity): State<IdentityService>,
    State(audit): State<AuditService>,
    Session(actor): Session,
    Params(id): Params<String>,
    context: RequestContext,
    body: JsonBody,
) -> Result<Response> {
    let product = products.visible(&id, Some(&actor.account_id)).await?;
    identity.require_role(&product.owner_org_id, &actor.account_id, OrgRole::Admin).await?;
    let mut fields = body.fields();
    let slug = fields.text("slug").required();
    fields.finish()?;

    products.remove(&product, &slug).await?;
    let metadata = json!({ "product_id": product.id, "slug": product.slug });
    record_event(&audit, &actor, "product.deleted", &product, metadata, context).await;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn list_versions(
    State(products): State<ProductService>,
    MaybeActor(actor): MaybeActor,
    Params(id): Params<String>,
) -> Result<Json<Value>> {
    let product = products.visible(&id, account_of(&actor)).await?;
    products.assert_readable(&product, actor.as_ref())?;
    let versions = products.list_versions(&product.id).await?;
    let contents = products.contents_of(&versions).await?;
    let data: Vec<Value> = versions.iter().map(|version| public_version(version, &contents)).collect();
    Ok(Json(json!({ "data": data })))
}

async fn read_version(
    State(products): State<ProductService>,
    MaybeActor(actor): MaybeActor,
    Params((id, version)): Params<(String, String)>,
    query: Query,
) -> Result<Json<Value>> {
    let product = products.visible(&id, account_of(&actor)).await?;
    products.assert_readable(&product, actor.as_ref())?;
    let version = if version == "latest" {
        let channel = validation::channel_of_query(query.fields().field("channel").any().optional())?;
        products.latest(&product.id, channel.unwrap_or("release")).await?
    } else {
        products.require_version(&product.id, &version).await?
    };
    Ok(Json(version_view(&products, version).await?))
}

/// Publishes a jar under a version the client chose. It only creates: every server checks
/// its download against the checksum of a version, so a published one never changes.
async fn publish(
    State(products): State<ProductService>,
    State(identity): State<IdentityService>,
    State(audit): State<AuditService>,
    AnyActor(actor): AnyActor,
    Params((id, version)): Params<(String, String)>,
    context: RequestContext,
    request: Request,
) -> Result<Response> {
    actor.require_scope(Scope::ArtifactWrite)?;
    let product = products.visible(&id, Some(&actor.account_id)).await?;
    identity.require_role(&product.owner_org_id, &actor.account_id, OrgRole::Maintainer).await?;
    let settings = identity.org_settings(&product.owner_org_id).await?;
    let max_file_bytes = u64::try_from(settings.max_file_bytes).map_err(Error::internal)?;
    let upload = read_multipart(request, max_file_bytes).await?;

    let by_person = actor.session_id().is_some();
    let (body, compatibility) = publication(&version, &upload)?;
    let mut fields = Fields::new(Some(&body));
    let version = validation::version(fields.text("version")).required();
    let upload = Upload {
        version: &version,
        channel: validation::channel(fields.field("channel")).unwrap_or("release"),
        changelog: fields.text("changelog").max(65536).optional(),
        compatibility,
        file_name: &upload.file.file_name,
        bytes: upload.file.bytes.clone(),
        uploaded_by: by_person.then_some(actor.account_id.as_str()),
    };
    fields.finish()?;

    let version = products.publish(&product, &settings, upload).await?;
    let source = if by_person { "web" } else { "ci" };
    let metadata = json!({ "product_id": product.id, "version": version.version, "source": source });
    record_event(&audit, &actor, "product.version_published", &product, metadata, context).await;
    Ok((StatusCode::CREATED, Json(version_view(&products, version).await?)).into_response())
}

/// Streams the jar. Anybody may download a public product. Another one asks for a
/// credential that may, on top of the membership a private one needs.
async fn download(
    State(app): State<AppState>,
    State(products): State<ProductService>,
    State(fleet): State<FleetService>,
    State(audit): State<AuditService>,
    MaybeActor(actor): MaybeActor,
    Params((id, version)): Params<(String, String)>,
    query: Query,
) -> Result<Response> {
    let product = products.visible(&id, account_of(&actor)).await?;
    if product.visibility != "public" {
        let actor = actor.as_ref().ok_or_else(|| {
            Error::unauthorized_because("artifact_read_required", "This artifact needs a token to download.")
        })?;
        actor.require_scope(Scope::ArtifactRead)?;
    }
    let version = products.require_version(&product.id, &version).await?;
    let file = products.require_file(&version.id).await?;
    let bytes = app.storage.open(&file.storage_key).await?;
    products.count_download(&product.id).await?;

    // The id of the server and not its key: a key is a credential, and a URL ends up in logs.
    if let (Some(server_id), Some(actor)) = (query.text("server"), &actor) {
        match fleet.require_server(server_id, &actor.account_id).await {
            Ok(server) => {
                let event = FleetEntry {
                    server_id: &server.id,
                    action: FleetAction::Download,
                    product_id: Some(&product.id),
                    version_id: Some(&version.id),
                    detail: Some(json!({ "version": version.version })),
                    bytes_sent: Some(file.size_bytes),
                };
                audit.record_fleet(event).await;
            }
            Err(Error::Api(_)) => {}
            Err(defect) => return Err(defect),
        }
    }
    jar_response(&file.file_name, file.size_bytes, &file.sha256, bytes)
}

async fn delete_version(
    State(products): State<ProductService>,
    State(identity): State<IdentityService>,
    State(audit): State<AuditService>,
    Session(actor): Session,
    Params((id, version)): Params<(String, String)>,
    context: RequestContext,
) -> Result<Response> {
    let product = products.visible(&id, Some(&actor.account_id)).await?;
    identity.require_role(&product.owner_org_id, &actor.account_id, OrgRole::Maintainer).await?;
    products.delete_version(&product, &version).await?;
    let metadata = json!({ "product_id": product.id, "version": version });
    record_event(&audit, &actor, "product.version_deleted", &product, metadata, context).await;
    Ok(StatusCode::NO_CONTENT.into_response())
}

fn account_of(actor: &Option<Actor>) -> Option<&str> {
    actor.as_ref().map(|actor| actor.account_id.as_str())
}

/// The fields of an upload as one body to validate, and the compatibility, which is JSON
/// inside a field and validated before the rest.
fn publication(version: &str, upload: &Multipart) -> Result<(Value, Vec<super::repository::Compatibility>)> {
    if upload.fields.contains_key("version") {
        // Refused also when the two agree: a script that names another version in its body
        // would publish the wrong one and hear of a success.
        return Err(Error::bad_request(
            "version_in_body",
            "The version belongs in the path, not the body. Publish to /products/:id/versions/:version.",
        ));
    }
    let compatibility = validation::compatibility(json_field(&upload.fields, "compatibility")?)?;
    let mut body = Map::from_iter([("version".to_owned(), json!(version))]);
    for name in ["channel", "changelog"] {
        if let Some(value) = upload.fields.get(name) {
            body.insert(name.to_owned(), json!(value));
        }
    }
    Ok((body.into(), compatibility.unwrap_or_default()))
}

async fn version_view(products: &ProductService, version: VersionRecord) -> Result<Value> {
    let contents = products.contents_of(std::slice::from_ref(&version)).await?;
    Ok(public_version(&version, &contents))
}

/// Everything about a product is in the log of its organization.
async fn record_event(
    audit: &AuditService,
    actor: &Actor,
    action: &str,
    product: &ProductRecord,
    metadata: Value,
    context: RequestContext,
) {
    let entry = AuditEntry {
        actor: Some(actor),
        subject: (SubjectType::Org, &product.owner_org_id),
        action,
        metadata: Some(metadata),
        ip: context.ip,
    };
    audit.record(entry).await;
}
