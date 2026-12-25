//! Who may call the central routes, and how often.
//!
//! A game server is no person and holds no session, so a central key is the only
//! credential here.

use axum::extract::{Request, State};
use axum::http::HeaderMap;
use axum::http::header::AUTHORIZATION;
use axum::middleware::Next;
use axum::response::Response;
use serde_json::json;

use super::keys::{CentralAuthenticator, CentralScope, PresentedRequest, grants};
use super::rate_limit::WindowLimiter;
use crate::config::Config;
use crate::error::{Error, Result};
use crate::http::{JsonBody, RequestContext};
use crate::state::AppState;
use crate::util::digest::sha256_hex;

/// The header in which a streamed upload declares the SHA-256 of its body. The guard runs
/// before such a body is read, so its handler has to check the bytes against it.
pub const CONTENT_SHA256_HEADER: &str = "x-mcc-content-sha256";

const WINDOW_MS: i64 = 60_000;

/// What the guard remembers between requests: used nonces and counted requests.
pub struct CentralGuard {
    authenticator: CentralAuthenticator,
    limiter: WindowLimiter,
}

impl CentralGuard {
    pub fn new(config: &Config) -> Self {
        Self {
            authenticator: CentralAuthenticator::new(config.central_key.as_deref(), WINDOW_MS),
            limiter: WindowLimiter::new(config.central_rate_limit_per_minute, WINDOW_MS),
        }
    }
}

/// Admits a request with the master key, or with the signature of an issued key that holds
/// `scope`, as long as the caller stays under its limit.
pub async fn require_central_key(
    State((app, scope)): State<(AppState, CentralScope)>,
    context: RequestContext,
    body: JsonBody,
    mut request: Request,
    next: Next,
) -> Result<Response> {
    let presented = PresentedRequest {
        authorization: header(request.headers(), AUTHORIZATION.as_str()),
        method: context.method.as_str(),
        path: &context.path_and_query,
        body_sha256: &body_sha256(&body, request.headers()),
    };
    let caller = app.central.authenticator.authenticate(&app, presented).await?.ok_or_else(|| {
        Error::unauthorized_because("invalid_server_token", "A valid central server key is required.")
    })?;
    if !grants(&caller.scopes, scope) {
        let message = format!("This key is not scoped to {}.", scope.name());
        return Err(Error::forbidden("scope_denied", message).with(json!({ "scope": scope.name() })));
    }
    app.central.limiter.take(&caller.id, app.now()).map_err(Error::too_many_requests)?;
    request.extensions_mut().insert(caller);
    Ok(next.run(request).await)
}

/// The hash a signature covers: of the JSON bytes when there were any, else the one an
/// upload declares, else of nothing.
fn body_sha256(body: &JsonBody, headers: &HeaderMap) -> String {
    let is_digest = |text: &&str| text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    match header(headers, CONTENT_SHA256_HEADER).filter(is_digest) {
        Some(declared) if body.raw.is_empty() => declared.to_owned(),
        _ => sha256_hex(&body.raw),
    }
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name)?.to_str().ok()
}
