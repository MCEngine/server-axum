//! The routes of accounts, their addresses and organizations.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use serde_json::{Value, json};

use super::repository::{AccountKind, AccountRecord, EmailRecord, ProfilePatch};
use super::service::IdentityService;
use super::validation::{self, OrgRole};
use super::view::public_account;
use crate::error::Result;
use crate::http::{Fields, JsonBody, Params, RequestContext};
use crate::modules::audit::{AuditEntry, AuditService, SubjectType};
use crate::modules::auth::{Actor, Session};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/accounts/{handle}", get(read_account).patch(update_profile))
        .route("/accounts/{handle}/handle", put(change_handle))
        .route("/me", get(read_self))
        .route("/me/orgs", get(list_own_orgs))
        .route("/me/emails", get(list_emails).post(add_email))
        .route("/me/emails/{id}", delete(remove_email))
        .route("/me/emails/{id}/primary", post(make_primary))
        .route("/orgs", post(create_org))
        .route("/orgs/{handle}/members", get(list_members).post(add_member))
        .route("/orgs/{handle}/members/{user_handle}", patch(change_role).delete(remove_member))
        .route("/orgs/{handle}/transfer", post(transfer))
        .route("/orgs/{handle}/settings", get(read_settings))
}

/// The one handle a body names.
fn named_handle(body: &JsonBody) -> Result<String> {
    let mut fields = body.fields();
    let handle = validation::handle(fields.text("handle")).required();
    fields.finish()?;
    Ok(handle)
}

fn role(fields: &mut Fields<'_>) -> OrgRole {
    fields.choice("role", OrgRole::NAMES).try_map(OrgRole::Member, "", OrgRole::parse).required()
}

async fn read_account(State(identity): State<IdentityService>, Params(handle): Params<String>) -> Result<Json<Value>> {
    Ok(Json(public_account(&identity.by_handle(&handle).await?)))
}

async fn read_self(State(identity): State<IdentityService>, Session(actor): Session) -> Result<Json<Value>> {
    Ok(Json(public_account(&identity.require_account(&actor.account_id).await?)))
}

async fn update_profile(
    State(identity): State<IdentityService>,
    Session(actor): Session,
    Params(handle): Params<String>,
    body: JsonBody,
) -> Result<Json<Value>> {
    let account = administered(&identity, &handle, &actor).await?;
    let mut fields = body.fields();
    let change = ProfilePatch {
        display_name: validation::display_name(fields.text("displayName")).optional(),
        bio: fields.text("bio").max(4096).patch(),
        avatar_url: validation::web_address(fields.text("avatarUrl")).max(2048).patch(),
    };
    fields.strict();
    fields.finish()?;
    Ok(Json(public_account(&identity.update_profile(&account.id, change).await?)))
}

async fn change_handle(
    State(identity): State<IdentityService>,
    State(audit): State<AuditService>,
    Session(actor): Session,
    Params(handle): Params<String>,
    context: RequestContext,
    body: JsonBody,
) -> Result<Json<Value>> {
    let account = administered(&identity, &handle, &actor).await?;
    let next = named_handle(&body)?;
    let changed = identity.change_handle(&account.id, &next).await?;
    let subject = match account.kind {
        AccountKind::Org => SubjectType::Org,
        AccountKind::User => SubjectType::Account,
    };
    let entry = AuditEntry {
        actor: Some(&actor),
        subject: (subject, &account.id),
        action: "account.handle_changed",
        metadata: Some(json!({ "from": account.handle, "to": next })),
        ip: context.ip,
    };
    audit.record(entry).await;
    Ok(Json(public_account(&changed)))
}

/// The organizations the caller belongs to. It never becomes a list of organizations:
/// there is no route for that.
async fn list_own_orgs(State(identity): State<IdentityService>, Session(actor): Session) -> Result<Json<Value>> {
    let mut data = Vec::new();
    for member in identity.list_orgs_of(&actor.account_id).await? {
        let org = identity.require_account(&member.org_id).await?;
        data.push(json!({ "role": member.role, "joined_at": member.created_at, "org": public_account(&org) }));
    }
    Ok(Json(json!({ "data": data })))
}

async fn list_emails(State(identity): State<IdentityService>, Session(actor): Session) -> Result<Json<Value>> {
    let emails = identity.list_emails(&actor.account_id).await?;
    Ok(Json(json!({ "data": emails.iter().map(own_email).collect::<Vec<_>>() })))
}

async fn add_email(
    State(identity): State<IdentityService>,
    Session(actor): Session,
    body: JsonBody,
) -> Result<Response> {
    let mut fields = body.fields();
    let email = validation::email(fields.text("email")).required();
    fields.finish()?;
    let added = identity.add_email(&actor.account_id, &email).await?;
    Ok((StatusCode::CREATED, Json(own_email(&added))).into_response())
}

async fn make_primary(
    State(identity): State<IdentityService>,
    Session(actor): Session,
    Params(id): Params<String>,
) -> Result<StatusCode> {
    identity.make_primary(&actor.account_id, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove_email(
    State(identity): State<IdentityService>,
    Session(actor): Session,
    Params(id): Params<String>,
) -> Result<StatusCode> {
    identity.remove_email(&actor.account_id, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn create_org(
    State(identity): State<IdentityService>,
    State(audit): State<AuditService>,
    Session(actor): Session,
    context: RequestContext,
    body: JsonBody,
) -> Result<Response> {
    let mut fields = body.fields();
    let handle = validation::handle(fields.text("handle")).required();
    let display_name = validation::display_name(fields.text("displayName")).required();
    fields.finish()?;
    let org = identity.create_org(&handle, &display_name, &actor.account_id).await?;
    record_event(&audit, &actor, &org, "org.created", json!({ "handle": org.handle }), context).await;
    Ok((StatusCode::CREATED, Json(public_account(&org))).into_response())
}

async fn list_members(
    State(identity): State<IdentityService>,
    Session(actor): Session,
    Params(handle): Params<String>,
) -> Result<Json<Value>> {
    let org = identity.by_handle(&handle).await?;
    identity.assert_may_administer(&org, &actor.account_id, OrgRole::Member).await?;
    let mut data = Vec::new();
    for member in identity.list_members(&org.id).await? {
        let user = identity.require_account(&member.user_id).await?;
        data.push(json!({ "role": member.role, "joined_at": member.created_at, "user": public_account(&user) }));
    }
    Ok(Json(json!({ "data": data })))
}

async fn add_member(
    State(identity): State<IdentityService>,
    State(audit): State<AuditService>,
    Session(actor): Session,
    Params(handle): Params<String>,
    context: RequestContext,
    body: JsonBody,
) -> Result<StatusCode> {
    let org = administered(&identity, &handle, &actor).await?;
    let mut fields = body.fields();
    let user_handle = validation::handle(fields.text("handle")).required();
    let role = role(&mut fields);
    fields.finish()?;
    let user = identity.by_handle(&user_handle).await?;
    identity.add_member(&org.id, &user.id, role, &actor.account_id).await?;
    let metadata = json!({ "user": user.handle, "role": role });
    record_event(&audit, &actor, &org, "org.member_added", metadata, context).await;
    Ok(StatusCode::NO_CONTENT)
}

async fn change_role(
    State(identity): State<IdentityService>,
    State(audit): State<AuditService>,
    Session(actor): Session,
    Params((handle, user_handle)): Params<(String, String)>,
    context: RequestContext,
    body: JsonBody,
) -> Result<StatusCode> {
    let org = administered(&identity, &handle, &actor).await?;
    let mut fields = body.fields();
    let role = role(&mut fields);
    fields.finish()?;
    let user = identity.by_handle(&user_handle).await?;
    identity.change_role(&org.id, &user.id, role).await?;
    let metadata = json!({ "user": user.handle, "role": role });
    record_event(&audit, &actor, &org, "org.member_role_changed", metadata, context).await;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove_member(
    State(identity): State<IdentityService>,
    State(audit): State<AuditService>,
    Session(actor): Session,
    Params((handle, user_handle)): Params<(String, String)>,
    context: RequestContext,
) -> Result<StatusCode> {
    let (org, user) = (identity.by_handle(&handle).await?, identity.by_handle(&user_handle).await?);
    // Nobody was asked before they were added, so everybody may leave.
    let needed = if user.id == actor.account_id { OrgRole::Member } else { OrgRole::Admin };
    identity.assert_may_administer(&org, &actor.account_id, needed).await?;
    identity.remove_member(&org.id, &user.id).await?;
    record_event(&audit, &actor, &org, "org.member_removed", json!({ "user": user.handle }), context).await;
    Ok(StatusCode::NO_CONTENT)
}

async fn transfer(
    State(identity): State<IdentityService>,
    State(audit): State<AuditService>,
    Session(actor): Session,
    Params(handle): Params<String>,
    context: RequestContext,
    body: JsonBody,
) -> Result<StatusCode> {
    let org = identity.by_handle(&handle).await?;
    identity.require_role(&org.id, &actor.account_id, OrgRole::Owner).await?;
    let heir = identity.by_handle(&named_handle(&body)?).await?;
    identity.transfer_ownership(&org.id, &actor.account_id, &heir.id).await?;
    record_event(&audit, &actor, &org, "org.ownership_transferred", json!({ "to": heir.handle }), context).await;
    Ok(StatusCode::NO_CONTENT)
}

async fn read_settings(
    State(identity): State<IdentityService>,
    Session(actor): Session,
    Params(handle): Params<String>,
) -> Result<Json<Value>> {
    let org = administered(&identity, &handle, &actor).await?;
    let settings = identity.org_settings(&org.id).await?;
    Ok(Json(json!({
        "membership_tier": settings.membership_tier,
        "storage_quota_bytes": settings.storage_quota_bytes,
        "storage_used_bytes": settings.storage_used_bytes,
        "max_file_bytes": settings.max_file_bytes,
    })))
}

/// The account of a path, which the caller must be or be an admin of.
async fn administered(identity: &IdentityService, handle: &str, actor: &Actor) -> Result<AccountRecord> {
    let account = identity.by_handle(handle).await?;
    identity.assert_may_administer(&account, &actor.account_id, OrgRole::Admin).await?;
    Ok(account)
}

async fn record_event(
    audit: &AuditService,
    actor: &Actor,
    org: &AccountRecord,
    action: &str,
    metadata: Value,
    context: RequestContext,
) {
    let subject = (SubjectType::Org, org.id.as_str());
    audit.record(AuditEntry { actor: Some(actor), subject, action, metadata: Some(metadata), ip: context.ip }).await;
}

/// An address as its owner sees it. Nobody else sees one.
fn own_email(email: &EmailRecord) -> Value {
    json!({
        "id": email.id,
        "email": email.email,
        "is_primary": email.is_primary,
        "verified": email.verified_at.is_some(),
    })
}
