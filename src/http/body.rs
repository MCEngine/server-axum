//! Reading a body, within a size and a time.
//!
//! A body is read by the extractor of the route, after everything the route demands of its
//! caller, so a stranger cannot fill the memory of the server.

use std::time::Duration;

use axum::body::Body;
use axum::extract::{FromRequest, Request};
use axum::http::HeaderMap;
use axum::http::header::{CONTENT_LENGTH, CONTENT_TYPE, TRANSFER_ENCODING};
use bytes::Bytes;
use http_body_util::{BodyExt, LengthLimitError, Limited};
use serde_json::{Value, json};

use crate::error::Error;
use crate::http::validate::Fields;
use crate::util::js;

pub const MEGABYTE: usize = 1024 * 1024;

/// The most bytes the body of a request may have. A guard that knows its caller puts it
/// into the extensions; without one it is a megabyte.
#[derive(Clone, Copy, Debug)]
pub struct BodyLimit(pub usize);

/// The JSON body, the last argument of a handler.
#[derive(Debug, Default)]
pub struct JsonBody {
    /// Absent when the request carried no JSON body.
    pub value: Option<Value>,
}

impl JsonBody {
    pub fn fields(&self) -> Fields<'_> {
        Fields::new(self.value.as_ref())
    }
}

impl<S: Sync> FromRequest<S> for JsonBody {
    type Rejection = Error;

    async fn from_request(request: Request, _: &S) -> Result<Self, Error> {
        if !carries_json(request.headers()) {
            return Ok(Self::default());
        }
        let BodyLimit(limit) = request.extensions().get().copied().unwrap_or(BodyLimit(MEGABYTE));
        parse(&read_body(request.into_body(), limit).await?).map(|value| Self { value: Some(value) })
    }
}

pub fn carries_json(headers: &HeaderMap) -> bool {
    let content_type = headers.get(CONTENT_TYPE).and_then(|value| value.to_str().ok()).unwrap_or_default();
    let is_json = content_type.split(';').next().unwrap_or_default().trim().eq_ignore_ascii_case("application/json");
    is_json && (headers.contains_key(CONTENT_LENGTH) || headers.contains_key(TRANSFER_ENCODING))
}

/// Half a minute and a second for each megabyte, or a client that sends a byte a minute
/// would hold its connection and memory for ever.
pub async fn read_body(body: Body, limit: usize) -> Result<Bytes, Error> {
    read_within(body, limit, Duration::from_secs(30 + (limit / MEGABYTE) as u64)).await
}

async fn read_within(body: Body, limit: usize, time: Duration) -> Result<Bytes, Error> {
    match tokio::time::timeout(time, Limited::new(body, limit).collect()).await {
        Ok(Ok(body)) => Ok(body.to_bytes()),
        Ok(Err(error)) if error.is::<LengthLimitError>() => {
            Err(Error::payload_too_large("payload_too_large", "The request body is larger than the limit.")
                .with(json!({ "limit": limit })))
        }
        _ => Err(Error::bad_request("incomplete_body", "The request body could not be read.")),
    }
}

fn parse(raw: &[u8]) -> Result<Value, Error> {
    if raw.is_empty() {
        return Ok(json!({}));
    }
    match serde_json::from_slice(raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(raw)) {
        Ok(value @ (Value::Object(_) | Value::Array(_))) => Ok(js::whole_numbers(value)),
        _ => Err(Error::bad_request("malformed_json", "The request body is not valid JSON.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn gives_up_on_a_body_that_never_ends() {
        let endless = Body::from_stream(futures_util::stream::pending::<Result<Bytes, std::io::Error>>());
        let error = read_within(endless, MEGABYTE, Duration::from_millis(10)).await.unwrap_err();
        assert_eq!(error.code(), Some("incomplete_body"));
    }
}
