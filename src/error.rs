//! The single error shape every route answers, as `wiki/information/api-contract.md`
//! specifies it.

use std::fmt;
use std::sync::Arc;

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};

/// What a route fails with.
///
/// `Api` was raised on purpose and is shown to the caller. `Internal` is a defect or an
/// outage: it is logged in full, and the caller gets a bare `internal_error`, because
/// its message may carry a query or a file path.
#[derive(Debug)]
pub enum Error {
    Api(Box<ApiError>),
    Internal(String),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// `code` is stable and what a client branches on. `message` is for a person.
#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub code: &'static str,
    pub message: String,
    pub details: Option<Value>,
}

/// Names each status by what it means, so the statuses this server answers stay countable.
impl Error {
    fn api(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self::Api(Box::new(ApiError { status, code, message: message.into(), details: None }))
    }

    pub fn bad_request(code: &'static str, message: impl Into<String>) -> Self {
        Self::api(StatusCode::BAD_REQUEST, code, message)
    }

    pub fn unauthorized() -> Self {
        Self::unauthorized_because("unauthorized", "Authentication is required.")
    }

    pub fn unauthorized_because(code: &'static str, message: impl Into<String>) -> Self {
        Self::api(StatusCode::UNAUTHORIZED, code, message)
    }

    pub fn forbidden(code: &'static str, message: impl Into<String>) -> Self {
        Self::api(StatusCode::FORBIDDEN, code, message)
    }

    pub fn not_found(code: &'static str, message: impl Into<String>) -> Self {
        Self::api(StatusCode::NOT_FOUND, code, message)
    }

    pub fn conflict(code: &'static str, message: impl Into<String>) -> Self {
        Self::api(StatusCode::CONFLICT, code, message)
    }

    pub fn payload_too_large(code: &'static str, message: impl Into<String>) -> Self {
        Self::api(StatusCode::PAYLOAD_TOO_LARGE, code, message)
    }

    /// The request was well-formed but what it carried is not usable.
    pub fn unprocessable(code: &'static str, message: impl Into<String>) -> Self {
        Self::api(StatusCode::UNPROCESSABLE_ENTITY, code, message)
    }

    pub fn too_many_requests(retry_after_seconds: i64) -> Self {
        Self::api(StatusCode::TOO_MANY_REQUESTS, "rate_limited", "Too many requests.")
            .with(json!({ "retry_after_seconds": retry_after_seconds }))
    }

    /// A service this one called for the caller failed or refused.
    pub fn bad_gateway(code: &'static str, message: impl Into<String>) -> Self {
        Self::api(StatusCode::BAD_GATEWAY, code, message)
    }

    pub fn insufficient_storage(code: &'static str, message: impl Into<String>) -> Self {
        Self::api(StatusCode::INSUFFICIENT_STORAGE, code, message)
    }

    pub fn internal(cause: impl fmt::Display) -> Self {
        Self::Internal(cause.to_string())
    }

    /// Adds the `details` of the envelope.
    pub fn with(mut self, details: Value) -> Self {
        if let Self::Api(error) = &mut self {
            error.details = Some(details);
        }
        self
    }

    /// The code of an error raised on purpose.
    pub fn code(&self) -> Option<&'static str> {
        match self {
            Self::Api(error) => Some(error.code),
            Self::Internal(_) => None,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Api(error) => f.write_str(&error.message),
            Self::Internal(cause) => f.write_str(cause),
        }
    }
}

impl std::error::Error for Error {}

impl From<crate::db::Error> for Error {
    fn from(error: crate::db::Error) -> Self {
        Self::internal(error)
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::internal(error)
    }
}

/// The error of a response, for `http::pipeline` to write: only there the request id is known.
#[derive(Clone)]
pub struct Raised(pub Arc<Error>);

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let mut response = StatusCode::INTERNAL_SERVER_ERROR.into_response();
        response.extensions_mut().insert(Raised(Arc::new(self)));
        response
    }
}
