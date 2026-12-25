//! The routes of signing in, of sessions and of API tokens.

use std::collections::HashMap;

use axum::extract::State;
use axum::http::header::{COOKIE, SET_COOKIE, USER_AGENT};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use serde_json::{Value, json};

use super::actor::{Actor, MaybeActor, Session};
use super::repository::ApiTokenRecord;
use super::service::{AuthService, Device, IssuedSession, NewApiToken, Registration};
use super::tokens::Scope;
use crate::error::{Error, Result};
use crate::http::{JsonBody, Params, RequestContext, Validated};
use crate::modules::audit::{AuditEntry, AuditService, SubjectType};
use crate::modules::identity::{AccountKind, AccountRecord, IdentityService, NewAccount, OrgRole, validation};
use crate::state::AppState;

const REFRESH_COOKIE: &str = "mcpm_refresh";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/auth/register", post(register))
        .route("/auth/login", post(login))
        .route("/auth/refresh", post(refresh))
        .route("/auth/logout", post(logout))
        .route("/me/password", put(change_password))
        .route("/me/sessions", get(list_sessions))
        .route("/me/sessions/{id}", delete(revoke_session))
        .route("/tokens", get(list_own_tokens).post(create_token))
        .route("/tokens/{id}", delete(revoke_own_token))
        .route("/orgs/{handle}/tokens", get(list_org_tokens).post(create_org_token))
        .route("/orgs/{handle}/tokens/{id}", delete(revoke_org_token))
}

async fn register(
    State(app): State<AppState>,
    State(auth): State<AuthService>,
    context: RequestContext,
    headers: HeaderMap,
    body: JsonBody,
) -> Result<Response> {
    if !app.config.registration_enabled {
        return Err(Error::forbidden("registration_closed", "This server takes no new accounts."));
    }
    limit_sign_ins(&app, &context)?;
    let mut fields = body.fields();
    let account = NewAccount {
        handle: validation::handle(fields.text("handle")).required(),
        display_name: validation::display_name(fields.text("displayName")).required(),
        email: validation::email(fields.text("email")).required(),
    };
    let password = new_password(fields.text("password"));
    let label = device_label(fields.text("deviceLabel"));
    fields.finish()?;
    let session = auth.register(Registration { account, password }, device(label, &headers, context)).await?;
    Ok((StatusCode::CREATED, signed_in(&app, session)).into_response())
}

async fn login(
    State(app): State<AppState>,
    State(auth): State<AuthService>,
    context: RequestContext,
    headers: HeaderMap,
    body: JsonBody,
) -> Result<Response> {
    limit_sign_ins(&app, &context)?;
    let mut fields = body.fields();
    let email = validation::email(fields.text("email")).required();
    let password = fields.text("password").min(1).max(256).required();
    let label = device_label(fields.text("deviceLabel"));
    fields.finish()?;
    let session = auth.login(&email, &password, device(label, &headers, context)).await?;
    Ok(signed_in(&app, session).into_response())
}

async fn refresh(State(app): State<AppState>, State(auth): State<AuthService>, headers: HeaderMap) -> Result<Response> {
    let token = refresh_token(&headers)
        .ok_or_else(|| Error::unauthorized_because("no_refresh_token", "No refresh token was presented."))?;
    Ok(signed_in(&app, auth.refresh(token).await?).into_response())
}

/// Works without an access token, which has often expired by the time somebody signs out.
async fn logout(State(auth): State<AuthService>, caller: MaybeActor, headers: HeaderMap) -> Result<Response> {
    if let Some(session_id) = caller.0.as_ref().and_then(Actor::session_id) {
        auth.logout(session_id).await?;
    }
    if let Some(token) = refresh_token(&headers) {
        auth.logout_by_refresh_token(token).await?;
    }
    let cleared = format!("{REFRESH_COOKIE}=; Path=/api/v1/auth; Expires=Thu, 01 Jan 1970 00:00:00 GMT");
    Ok((StatusCode::NO_CONTENT, [(SET_COOKIE, cleared)]).into_response())
}

async fn change_password(
    State(app): State<AppState>,
    State(auth): State<AuthService>,
    State(audit): State<AuditService>,
    Session(actor): Session,
    context: RequestContext,
    body: JsonBody,
) -> Result<StatusCode> {
    limit_sign_ins(&app, &context)?;
    let mut fields = body.fields();
    let current = fields.text("currentPassword").min(1).max(256).required();
    let next = new_password(fields.text("newPassword"));
    fields.finish()?;
    auth.change_password(&actor.account_id, actor.session_id().unwrap_or_default(), &current, &next).await?;
    let subject = (SubjectType::Account, actor.account_id.as_str());
    record_event(&audit, &actor, subject, "account.password_changed", None, context).await;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_sessions(State(auth): State<AuthService>, Session(actor): Session) -> Result<Json<Value>> {
    let sessions = auth.list_sessions(&actor.account_id).await?;
    let view = |session: &super::SessionRecord| {
        let mut view = json!({
            "id": session.id,
            "created_at": session.created_at,
            "last_used_at": session.last_used_at,
            "expires_at": session.expires_at,
            "current": actor.session_id() == Some(session.id.as_str()),
        });
        let texts = [
            ("device_label", &session.device_label),
            ("user_agent", &session.user_agent),
            ("ip_last_seen", &session.ip_last_seen),
        ];
        for (name, text) in texts {
            if let Some(text) = text {
                view[name] = json!(text);
            }
        }
        view
    };
    Ok(Json(json!({ "data": sessions.iter().map(view).collect::<Vec<_>>() })))
}

async fn revoke_session(
    State(auth): State<AuthService>,
    Session(actor): Session,
    Params(id): Params<String>,
) -> Result<StatusCode> {
    auth.revoke_session(&actor.account_id, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_own_tokens(
    State(auth): State<AuthService>,
    State(identity): State<IdentityService>,
    Session(actor): Session,
) -> Result<Json<Value>> {
    list_tokens(&auth, &identity, &actor.account_id).await
}

/// Answers the token, which no other route does: only its hash is stored.
async fn create_token(
    State(auth): State<AuthService>,
    State(identity): State<IdentityService>,
    State(audit): State<AuditService>,
    Session(actor): Session,
    context: RequestContext,
    body: JsonBody,
) -> Result<Response> {
    let request = TokenRequest::read(&body)?;
    let owner_id = request.owner_account_id.as_deref().unwrap_or(&actor.account_id);
    // The token acts as its owner, and account ids are public.
    if owner_id != actor.account_id {
        let owner = identity.require_account(owner_id).await?;
        identity.assert_may_administer(&owner, &actor.account_id, OrgRole::Admin).await?;
    }
    let (token, record) = auth.create_api_token(request.for_owner(owner_id, &actor)).await?;
    record_token(&audit, &actor, &record, &request.scopes, context).await;
    created(&identity, &actor, token, &record).await
}

async fn revoke_own_token(
    State(auth): State<AuthService>,
    State(audit): State<AuditService>,
    Session(actor): Session,
    Params(id): Params<String>,
    context: RequestContext,
) -> Result<StatusCode> {
    auth.revoke_api_token(&actor.account_id, &id).await?;
    record_event(&audit, &actor, (SubjectType::Token, &id), "token.revoked", None, context).await;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_org_tokens(
    State(auth): State<AuthService>,
    State(identity): State<IdentityService>,
    Session(actor): Session,
    Params(handle): Params<String>,
) -> Result<Json<Value>> {
    let org = administered_org(&identity, &handle, &actor).await?;
    list_tokens(&auth, &identity, &org.id).await
}

/// Mints a token that belongs to an organization, so it goes on working when the person
/// who made it leaves.
async fn create_org_token(
    State(auth): State<AuthService>,
    State(identity): State<IdentityService>,
    State(audit): State<AuditService>,
    Session(actor): Session,
    Params(handle): Params<String>,
    context: RequestContext,
    body: JsonBody,
) -> Result<Response> {
    let org = administered_org(&identity, &handle, &actor).await?;
    let request = TokenRequest::read(&body)?;
    let (token, record) = auth.create_api_token(request.for_owner(&org.id, &actor)).await?;
    record_token(&audit, &actor, &record, &request.scopes, context).await;
    created(&identity, &actor, token, &record).await
}

async fn revoke_org_token(
    State(auth): State<AuthService>,
    State(identity): State<IdentityService>,
    State(audit): State<AuditService>,
    Session(actor): Session,
    Params((handle, id)): Params<(String, String)>,
    context: RequestContext,
) -> Result<StatusCode> {
    let org = administered_org(&identity, &handle, &actor).await?;
    auth.revoke_api_token(&org.id, &id).await?;
    let metadata = json!({ "token": id });
    record_event(&audit, &actor, (SubjectType::Org, &org.id), "token.revoked", Some(metadata), context).await;
    Ok(StatusCode::NO_CONTENT)
}

/// The body that asks for a token.
struct TokenRequest {
    name: String,
    scopes: Vec<String>,
    owner_account_id: Option<String>,
    expires_in_days: Option<i64>,
}

impl TokenRequest {
    fn read(body: &JsonBody) -> Result<Self> {
        let mut fields = body.fields();
        let request = Self {
            name: fields.text("name").trim().min(1).max(64).required(),
            scopes: fields
                .field("scopes")
                .list()
                .min(1)
                .each(|scope| scope.choice(Scope::NAMES).required().to_owned())
                .required(),
            owner_account_id: fields.text("ownerAccountId").optional(),
            expires_in_days: fields.int("expiresInDays").positive().max(3650).nullish(),
        };
        fields.finish()?;
        Ok(request)
    }

    fn for_owner<'a>(&'a self, owner_account_id: &'a str, actor: &'a Actor) -> NewApiToken<'a> {
        NewApiToken {
            owner_account_id,
            created_by: &actor.account_id,
            name: &self.name,
            scopes: &self.scopes,
            expires_in_days: self.expires_in_days,
        }
    }
}

/// Refuses an address that tried too many passwords, before one is hashed.
fn limit_sign_ins(app: &AppState, context: &RequestContext) -> Result<()> {
    app.sign_ins.take(&context.origin(), app.now()).map_err(Error::too_many_requests)
}

/// A length and no rule about characters, which mostly makes people write `Password1!`.
fn new_password(field: Validated<'_, String>) -> String {
    field.min(12).max(256).required()
}

fn device_label(field: Validated<'_, String>) -> Option<String> {
    field.max(64).optional()
}

fn device(label: Option<String>, headers: &HeaderMap, context: RequestContext) -> Device {
    let user_agent = headers.get(USER_AGENT).and_then(|value| value.to_str().ok()).map(str::to_owned);
    Device { label, user_agent, ip: context.ip }
}

fn refresh_token(headers: &HeaderMap) -> Option<&str> {
    let cookies = headers.get_all(COOKIE).into_iter().filter_map(|value| value.to_str().ok());
    let mut cookies = cookies.flat_map(|header| header.split("; ")).filter_map(|cookie| cookie.split_once('='));
    cookies.find(|(name, value)| *name == REFRESH_COOKIE && !value.is_empty()).map(|(_, token)| token)
}

/// The access token in the body, and the refresh token in a cookie that no script reads.
fn signed_in(app: &AppState, session: IssuedSession) -> impl IntoResponse {
    let secure = if app.config.is_production() { "; Secure" } else { "" };
    let cookie = format!(
        "{REFRESH_COOKIE}={}; Max-Age={}; Path=/api/v1/auth; HttpOnly{secure}; SameSite=Lax",
        session.refresh_token, app.config.refresh_token_ttl_seconds
    );
    let body = json!({
        "access_token": session.access_token,
        "expires_in": session.expires_in,
        "token_type": "Bearer",
    });
    ([(SET_COOKIE, cookie)], Json(body))
}

/// An organization whose tokens the caller may manage, which its admins may.
async fn administered_org(identity: &IdentityService, handle: &str, actor: &Actor) -> Result<AccountRecord> {
    let account = identity.by_handle(handle).await?;
    if account.kind != AccountKind::Org {
        return Err(Error::not_found("account_not_found", "No such organization."));
    }
    identity.assert_may_administer(&account, &actor.account_id, OrgRole::Admin).await?;
    Ok(account)
}

async fn list_tokens(auth: &AuthService, identity: &IdentityService, owner_id: &str) -> Result<Json<Value>> {
    let tokens = auth.list_api_tokens(owner_id).await?;
    let mut creators = HashMap::new();
    let mut data = Vec::with_capacity(tokens.len());
    for token in &tokens {
        if !creators.contains_key(&token.created_by) {
            creators.insert(&token.created_by, identity.require_account(&token.created_by).await?);
        }
        if let Some(creator) = creators.get(&token.created_by) {
            data.push(public_token(token, creator)?);
        }
    }
    Ok(Json(json!({ "data": data })))
}

async fn created(
    identity: &IdentityService,
    actor: &Actor,
    token: String,
    record: &ApiTokenRecord,
) -> Result<Response> {
    let mut view = public_token(record, &identity.require_account(&actor.account_id).await?)?;
    view["token"] = json!(token);
    Ok((StatusCode::CREATED, Json(view)).into_response())
}

/// A token of an organization is filed under it, whose admins read that trail.
async fn record_token(
    audit: &AuditService,
    actor: &Actor,
    token: &ApiTokenRecord,
    scopes: &[String],
    context: RequestContext,
) {
    let subject = match token.owner_account_id == actor.account_id {
        true => (SubjectType::Token, token.id.as_str()),
        false => (SubjectType::Org, token.owner_account_id.as_str()),
    };
    let metadata = json!({ "token": token.id, "name": token.name, "scopes": scopes });
    record_event(audit, actor, subject, "token.created", Some(metadata), context).await;
}

async fn record_event(
    audit: &AuditService,
    actor: &Actor,
    subject: (SubjectType, &str),
    action: &str,
    metadata: Option<Value>,
    context: RequestContext,
) {
    audit.record(AuditEntry { actor: Some(actor), subject, action, metadata, ip: context.ip }).await;
}

/// A token as its owner sees it, without its secret, and with the person who made it.
fn public_token(record: &ApiTokenRecord, creator: &AccountRecord) -> Result<Value> {
    let scopes: Value = serde_json::from_str(&record.scopes).map_err(Error::internal)?;
    let mut view = json!({
        "id": record.id,
        "name": record.name,
        "prefix": record.token_prefix,
        "scopes": scopes,
        "created_at": record.created_at,
        "created_by": { "id": creator.id, "handle": creator.handle, "display_name": creator.display_name },
    });
    if let Some(expires_at) = record.expires_at {
        view["expires_at"] = json!(expires_at);
    }
    if let Some(last_used_at) = record.last_used_at {
        view["last_used_at"] = json!(last_used_at);
    }
    Ok(view)
}
