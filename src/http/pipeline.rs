//! What happens around every route: the request id, the body, the error envelope and
//! the entity tag.

use std::net::SocketAddr;
use std::sync::LazyLock;

use axum::Router;
use axum::body::{Body, HttpBody};
use axum::extract::{ConnectInfo, Request};
use axum::http::header::{
    CACHE_CONTROL, CONTENT_LENGTH, CONTENT_TYPE, ETAG, IF_NONE_MATCH, RETRY_AFTER, TRANSFER_ENCODING,
};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use bytes::Bytes;
use http_body_util::{BodyExt, LengthLimitError, Limited};
use regex::Regex;
use serde_json::{Value, json};
use sha1::{Digest, Sha1};
use tower::ServiceExt;

use crate::error::{ApiError, Error, Raised};
use crate::http::context::{JsonBody, RequestContext};
use crate::util::js;
use crate::util::logger::Logger;

const MEGABYTE: usize = 1024 * 1024;
const REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");
const JSON: HeaderValue = HeaderValue::from_static("application/json; charset=utf-8");

/// The longest text of an address, which is what the columns for one hold.
const MAX_IP: usize = 45;
/// The plugins that save whole inventories, passes or transcripts in one request.
const LARGE_BODIES: [&str; 5] =
    ["/api/mcmultiverse", "/api/mcrealm", "/api/mcpass", "/api/mcbackpack", "/api/mcagents-chat"];

/// Wraps the routes in the pipeline.
pub fn serve_with(routes: Router, logger: Logger) -> Router {
    let routes = routes.fallback(no_route);
    Router::new().fallback(move |request: Request| answer(routes.clone(), logger.clone(), request))
}

pub async fn no_route() -> Error {
    Error::not_found("route_not_found", "No such route.")
}

async fn answer(routes: Router, logger: Logger, request: Request) -> Response {
    let context = context_of(&request);
    let conditions = Conditions::of(&request);
    let response = match prepare(request, &context).await {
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

fn context_of(request: &Request) -> RequestContext {
    static SAFE_ID: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[A-Za-z0-9._-]{1,128}$").expect("a valid pattern"));

    let header = |name: &str| request.headers().get(name).and_then(|value| value.to_str().ok());
    // Kept only when it is safe to write into a header and a log line.
    let id = header("x-request-id").filter(|id| SAFE_ID.is_match(id));
    let forwarded = header("x-forwarded-for").and_then(|list| list.split(',').next()).map(str::trim);
    let connection = request.extensions().get::<ConnectInfo<SocketAddr>>().map(|info| info.0.ip().to_string());
    RequestContext {
        id: id.map_or_else(|| uuid::Uuid::new_v4().to_string(), str::to_owned),
        method: request.method().clone(),
        path_and_query: request.uri().path_and_query().map_or("/", |path| path.as_str()).to_owned(),
        ip: forwarded.filter(|ip| (1..=MAX_IP).contains(&ip.len())).map(str::to_owned).or(connection),
    }
}

/// Reads a JSON body, and lets a path with a slash at its end find its route.
async fn prepare(request: Request, context: &RequestContext) -> Result<Request, Error> {
    let (mut parts, mut body) = request.into_parts();
    if carries_json(&parts.headers) {
        let limit = if LARGE_BODIES.iter().any(|prefix| is_under(context.path(), prefix)) { 8 } else { 1 } * MEGABYTE;
        parts.extensions.insert(read_json(body, limit).await?);
        body = Body::empty();
    }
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

fn is_under(path: &str, prefix: &str) -> bool {
    path.strip_prefix(prefix).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

fn carries_json(headers: &HeaderMap) -> bool {
    let content_type = headers.get(CONTENT_TYPE).and_then(|value| value.to_str().ok()).unwrap_or_default();
    let is_json = content_type.split(';').next().unwrap_or_default().trim().eq_ignore_ascii_case("application/json");
    is_json && (headers.contains_key(CONTENT_LENGTH) || headers.contains_key(TRANSFER_ENCODING))
}

async fn read_json(body: Body, limit: usize) -> Result<JsonBody, Error> {
    let raw = match Limited::new(body, limit).collect().await {
        Ok(body) => body.to_bytes(),
        Err(error) if error.is::<LengthLimitError>() => {
            return Err(Error::payload_too_large("payload_too_large", "The request body is larger than the limit.")
                .with(json!({ "limit": limit })));
        }
        Err(_) => return Err(Error::bad_request("incomplete_body", "The request body could not be read.")),
    };
    if raw.is_empty() {
        return Ok(JsonBody { raw, value: Some(json!({})) });
    }
    let text = raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&raw);
    match serde_json::from_slice(text) {
        Ok(value @ (Value::Object(_) | Value::Array(_))) => Ok(JsonBody { value: Some(js::whole_numbers(value)), raw }),
        _ => Err(Error::bad_request("malformed_json", "The request body is not valid JSON.")),
    }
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
    fn knows_a_path_from_its_neighbour() {
        assert!(is_under("/api/mcpass/items", "/api/mcpass"));
        assert!(!is_under("/api/mcpassport", "/api/mcpass"));
    }
}
