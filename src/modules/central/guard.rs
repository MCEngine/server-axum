//! Who may call the central routes, and how often.
//!
//! A game server is no person and holds no session, so a central key is the only
//! credential here.

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::HeaderMap;
use axum::http::header::AUTHORIZATION;
use axum::middleware::Next;
use axum::response::Response;
use serde_json::json;

use super::keys::{CentralAuthenticator, CentralCaller, CentralScope, PresentedRequest, grants};
use crate::config::Config;
use crate::error::{Error, Result};
use crate::http::{BodyLimit, MEGABYTE, RequestContext, carries_json, read_body};
use crate::state::AppState;
use crate::util::clock::Timestamp;
use crate::util::digest::sha256_hex;
use crate::util::rate_limit::WindowLimiter;

/// The header in which a streamed upload declares the SHA-256 of its body. The guard runs
/// before such a body is read, so its handler has to check the bytes against it.
pub const CONTENT_SHA256_HEADER: &str = "x-mcc-content-sha256";

const WINDOW_MS: i64 = 60_000;
const FAILURES_PER_WINDOW: u32 = 30;
/// Whole inventories, passes and transcripts travel in one body.
const MAX_BODY: usize = 64 * MEGABYTE;
/// The routes that ask an AI or read the whole log. No other request is counted: a refused
/// save would lose what a player did.
const COSTLY: [&str; 2] = ["/api/mcagents/ask_global", "/api/mclog/logs/search"];

/// What the guard remembers between requests: used nonces and counted requests.
pub struct CentralGuard {
    authenticator: CentralAuthenticator,
    costly: WindowLimiter,
    failures: WindowLimiter,
}

impl CentralGuard {
    pub fn new(config: &Config, start: Timestamp) -> Self {
        Self {
            authenticator: CentralAuthenticator::new(config.central_key.as_deref(), WINDOW_MS, start),
            costly: WindowLimiter::new(config.central_rate_limit_per_minute, WINDOW_MS),
            failures: WindowLimiter::new(FAILURES_PER_WINDOW, WINDOW_MS),
        }
    }
}

/// Admits a request with the master key, or with the signature of an issued key that holds
/// `scope`. The handler finds who called as `Extension<CentralCaller>`.
pub async fn require_central_key(
    State((app, scope)): State<(AppState, CentralScope)>,
    context: RequestContext,
    mut request: Request,
    next: Next,
) -> Result<Response> {
    let guard = &app.central;
    let Some(caller) = authenticate(&app, &context, &mut request).await? else {
        guard.failures.take(&context.origin(), app.now()).map_err(Error::too_many_requests)?;
        return Err(Error::unauthorized_because("invalid_server_token", "A valid central server key is required."));
    };
    if !grants(&caller.scopes, scope) {
        let message = format!("This key is not scoped to {}.", scope.name());
        return Err(Error::forbidden("scope_denied", message).with(json!({ "scope": scope.name() })));
    }
    if COSTLY.contains(&context.path().trim_end_matches('/')) {
        guard.costly.take(&caller.id, app.now()).map_err(Error::too_many_requests)?;
    }
    request.extensions_mut().insert(BodyLimit(MAX_BODY));
    request.extensions_mut().insert(caller);
    Ok(next.run(request).await)
}

/// Looks at the headers first: a body is read only for a key that is in force, and stays in
/// the request for its handler.
async fn authenticate(
    app: &AppState,
    context: &RequestContext,
    request: &mut Request,
) -> Result<Option<CentralCaller>> {
    let CentralGuard { authenticator, failures, .. } = &app.central;
    let Some(authorization) = header(request.headers(), AUTHORIZATION.as_str()) else { return Ok(None) };
    if let Some(caller) = authenticator.by_master_key(authorization) {
        return Ok(Some(caller));
    }
    let Some(claimed) = authenticator.claimed_key(app, authorization).await? else { return Ok(None) };
    // Counted by key too, so one server with a broken key does not stop its neighbours.
    let suspect = format!("{} {}", context.origin(), claimed.id());
    failures.check(&suspect, app.now()).map_err(Error::too_many_requests)?;
    let body_sha256 = body_sha256(request).await?;
    let presented =
        PresentedRequest { method: context.method.as_str(), path: &context.path_and_query, body_sha256: &body_sha256 };
    let caller = authenticator.by_signature(app, claimed, presented).await?;
    if caller.is_none() {
        failures.take(&suspect, app.now()).map_err(Error::too_many_requests)?;
    }
    Ok(caller)
}

/// The hash a signature covers: of a JSON body, else the one an upload declares, else of
/// nothing.
async fn body_sha256(request: &mut Request) -> Result<String> {
    if carries_json(request.headers()) {
        let body = read_body(std::mem::take(request.body_mut()), MAX_BODY).await?;
        let hash = sha256_hex(&body);
        *request.body_mut() = Body::from(body);
        return Ok(hash);
    }
    let is_digest = |text: &&str| text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    let declared = header(request.headers(), CONTENT_SHA256_HEADER).filter(is_digest);
    Ok(declared.map_or_else(|| sha256_hex(b""), str::to_owned))
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name)?.to_str().ok()
}
