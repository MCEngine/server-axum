//! What happens around every route: the request id, the address of the client, the error
//! envelope and the entity tag.

use std::net::{IpAddr, SocketAddr};
use std::sync::{LazyLock, Once};

use axum::Router;
use axum::body::{Body, HttpBody};
use axum::extract::{ConnectInfo, Request};
use axum::http::header::{CACHE_CONTROL, CONTENT_LENGTH, CONTENT_TYPE, ETAG, IF_NONE_MATCH, RETRY_AFTER};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use bytes::Bytes;
use http_body_util::BodyExt;
use regex::Regex;
use serde_json::json;
use sha1::{Digest, Sha1};
use tower::ServiceExt;

use crate::error::{ApiError, Error, Raised};
use crate::http::context::RequestContext;
use crate::util::logger::Logger;

const REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");
const FORWARDED_FOR: HeaderName = HeaderName::from_static("x-forwarded-for");
const JSON: HeaderValue = HeaderValue::from_static("application/json; charset=utf-8");

/// Wraps the routes in the pipeline, behind this many proxies that append to
/// `X-Forwarded-For`.
pub fn serve_with(routes: Router, logger: Logger, trusted_proxies: usize) -> Router {
    let routes = routes.fallback(no_route);
    Router::new().fallback(move |request: Request| answer(routes.clone(), logger.clone(), trusted_proxies, request))
}

pub async fn no_route() -> Error {
    Error::not_found("route_not_found", "No such route.")
}

async fn answer(routes: Router, logger: Logger, trusted_proxies: usize, request: Request) -> Response {
    warn_of_unknown_proxy(request.headers(), trusted_proxies, &logger);
    let context = context_of(&request, trusted_proxies);
    let conditions = Conditions::of(&request);
    let response = match prepare(request, &context) {
        // A task of its own, so a handler finishes what it started when the client
        // leaves, and a panic is an error of this request only.
        Ok(request) => match tokio::spawn(routes.oneshot(request)).await {
            Ok(Ok(response)) => response,
            Err(panic) => Error::internal(panic).into_response(),
        },
        Err(error) => error.into_response(),
    };
    let response =
        if response.status() == StatusCode::METHOD_NOT_ALLOWED { no_route().await.into_response() } else { response };
    let response = match response.extensions().get::<Raised>() {
        Some(Raised(error)) => envelope(error, &context, &logger),
        None => response,
    };
    let mut response = tag(response, &conditions).await;
    if let Ok(id) = HeaderValue::from_str(&context.id) {
        response.headers_mut().insert(REQUEST_ID, id);
    }
    response
}

fn context_of(request: &Request, trusted_proxies: usize) -> RequestContext {
    static SAFE_ID: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[A-Za-z0-9._-]{1,128}$").expect("a valid pattern"));

    // Kept only when it is safe to write into a header and a log line.
    let id = request.headers().get(REQUEST_ID).and_then(|id| id.to_str().ok()).filter(|id| SAFE_ID.is_match(id));
    let connection = request.extensions().get::<ConnectInfo<SocketAddr>>().map(|info| info.0.ip());
    let address = forwarded_address(request.headers(), trusted_proxies).or(connection);
    RequestContext {
        id: id.map_or_else(|| uuid::Uuid::new_v4().to_string(), str::to_owned),
        method: request.method().clone(),
        path_and_query: request.uri().path_and_query().map_or("/", |path| path.as_str()).to_owned(),
        ip: address.map(|address| address.to_canonical().to_string()),
    }
}

/// The address the outermost trusted proxy saw. Each proxy appends one, so whatever the
/// client wrote itself stands to the left of it.
fn forwarded_address(headers: &HeaderMap, trusted_proxies: usize) -> Option<IpAddr> {
    if trusted_proxies == 0 {
        return None;
    }
    let values = headers.get_all(FORWARDED_FOR).into_iter().filter_map(|value| value.to_str().ok());
    let addresses: Vec<&str> = values.flat_map(|list| list.split(',')).collect();
    addresses[addresses.len().checked_sub(trusted_proxies)?].trim().parse().ok()
}

/// Without this every client behind the proxy counts as one, and one of them can use up the
/// logins of all.
fn warn_of_unknown_proxy(headers: &HeaderMap, trusted_proxies: usize, logger: &Logger) {
    static ONCE: Once = Once::new();
    if trusted_proxies == 0 && headers.contains_key(FORWARDED_FOR) {
        ONCE.call_once(|| {
            logger.warn("X-Forwarded-For is ignored: set TRUSTED_PROXY_HOPS when a proxy sends it", json!({}));
        });
    }
}

/// Lets a path with a slash at its end find its route, and a `HEAD` the route of its `GET`.
fn prepare(request: Request, context: &RequestContext) -> Result<Request, Error> {
    let (mut parts, body) = request.into_parts();
    parts.extensions.insert(context.clone());
    if parts.method == Method::HEAD {
        parts.method = Method::GET;
    }
    if let Some(path) = parts.uri.path().strip_suffix('/').filter(|path| !path.is_empty()) {
        let query = parts.uri.query().map(|query| format!("?{query}")).unwrap_or_default();
        parts.uri = format!("{path}{query}").parse::<Uri>().map_err(Error::internal)?;
    }
    Ok(Request::from_parts(parts, body))
}

/// Writes an error as the one shape the contract promises, and logs it.
fn envelope(error: &Error, context: &RequestContext, logger: &Logger) -> Response {
    let ApiError { status, code, message, details } = match error {
        Error::Api(error) => {
            logger.warn(
                "request rejected",
                json!({
                    "requestId": context.id,
                    "status": error.status.as_u16(),
                    "code": error.code,
                    "path": context.path(),
                }),
            );
            &**error
        }
        Error::Internal(cause) => {
            logger.error("unhandled error", json!({ "requestId": context.id, "path": context.path(), "error": cause }));
            &ApiError {
                status: StatusCode::INTERNAL_SERVER_ERROR,
                code: "internal_error",
                message: "Something went wrong.".to_owned(),
                details: Some(json!({ "request_id": context.id })),
            }
        }
    };
    let mut body = json!({ "error": { "code": code, "message": message } });
    if let Some(details) = details {
        body["error"]["details"] = details.clone();
    }
    let mut response = (*status, axum::Json(body)).into_response();
    let retry_after = details.as_ref().and_then(|details| details["retry_after_seconds"].as_i64());
    if let (&StatusCode::TOO_MANY_REQUESTS, Some(seconds)) = (status, retry_after) {
        response.headers_mut().insert(RETRY_AFTER, seconds.into());
    }
    response
}

/// What the caller already has, from its request.
struct Conditions {
    known_tags: Option<String>,
}

impl Conditions {
    fn of(request: &Request) -> Self {
        let header = |name| request.headers().get(name).and_then(|value: &HeaderValue| value.to_str().ok());
        let reads = matches!(*request.method(), Method::GET | Method::HEAD);
        let forces = header(CACHE_CONTROL).is_some_and(|value| value.contains("no-cache"));
        let known_tags = header(IF_NONE_MATCH).filter(|_| reads && !forces).map(str::to_owned);
        Self { known_tags }
    }

    fn already_has(&self, tag: &str) -> bool {
        let plain = |tag: &str| tag.trim().trim_start_matches("W/").to_owned();
        self.known_tags
            .as_ref()
            .is_some_and(|known| known.trim() == "*" || known.split(',').any(|known| plain(known) == plain(tag)))
    }
}

/// Gives a JSON answer its entity tag, and answers 304 when the caller already has it.
/// A stream is left alone.
async fn tag(response: Response, conditions: &Conditions) -> Response {
    let is_json =
        response.headers().get(CONTENT_TYPE).is_some_and(|value| value.as_bytes().starts_with(b"application/json"));
    if !is_json || response.body().size_hint().exact().is_none() {
        return response;
    }
    let (mut parts, body) = response.into_parts();
    let bytes = body.collect().await.map(|body| body.to_bytes()).unwrap_or_default();
    let tag = entity_tag(&bytes);
    parts.headers.insert(CONTENT_TYPE, JSON);
    if let Ok(value) = HeaderValue::from_str(&tag) {
        parts.headers.insert(ETAG, value);
    }
    if parts.status.is_success() && conditions.already_has(&tag) {
        parts.status = StatusCode::NOT_MODIFIED;
        parts.headers.remove(CONTENT_TYPE);
        parts.headers.remove(CONTENT_LENGTH);
        return Response::from_parts(parts, Body::empty());
    }
    parts.headers.insert(CONTENT_LENGTH, bytes.len().into());
    Response::from_parts(parts, Body::from(bytes))
}

/// The tag Express gives a body: its length in hex and the start of its SHA-1.
fn entity_tag(bytes: &Bytes) -> String {
    let hash = STANDARD.encode(Sha1::digest(bytes));
    format!("W/\"{:x}-{}\"", bytes.len(), &hash[..27])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_a_body_as_express_does() {
        assert_eq!(entity_tag(&Bytes::from_static(b"{\"status\":\"ok\"}")), "W/\"f-VaSQ4oDUiZblZNAEkkN+sX+q3Sg\"");
    }

    #[test]
    fn believes_only_what_a_trusted_proxy_wrote() {
        let mut headers = HeaderMap::new();
        headers.append(FORWARDED_FOR, HeaderValue::from_static("6.6.6.6, 203.0.113.9"));
        headers.append(FORWARDED_FOR, HeaderValue::from_static("10.0.0.2"));
        let seen = |proxies| forwarded_address(&headers, proxies).map(|address| address.to_string());
        assert_eq!(seen(0), None);
        assert_eq!(seen(1).as_deref(), Some("10.0.0.2"));
        assert_eq!(seen(2).as_deref(), Some("203.0.113.9"));
        assert_eq!(seen(4), None);
        headers.append(FORWARDED_FOR, HeaderValue::from_static("no address"));
        assert_eq!(forwarded_address(&headers, 1), None);
    }
}
