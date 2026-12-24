//! Who is making a request, and what a handler can demand of them.

use std::convert::Infallible;

use axum::extract::{FromRequestParts, Request, State};
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use super::service::AuthService;
use super::tokens::Scope;
use crate::error::{Error, Result};
use crate::state::AppState;

/// Resolved from the credential of a request, never from its body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Actor {
    pub account_id: String,
    pub credential: Credential,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Credential {
    /// A signed-in person.
    Session { id: String },
    /// A machine with an API token.
    Token { id: String, scopes: Vec<Scope> },
}

impl Actor {
    pub fn session_id(&self) -> Option<&str> {
        match &self.credential {
            Credential::Session { id } => Some(id),
            Credential::Token { .. } => None,
        }
    }

    pub fn token_id(&self) -> Option<&str> {
        match &self.credential {
            Credential::Session { .. } => None,
            Credential::Token { id, .. } => Some(id),
        }
    }

    /// Refuses a token without this scope. A person satisfies any scope. It is 403 and
    /// not 404: the token is known, and hiding what exists from it only makes the
    /// failure harder to understand.
    pub fn require_scope(&self, scope: Scope) -> Result<()> {
        match &self.credential {
            Credential::Token { scopes, .. } if !scopes.contains(&scope) => {
                let held: Vec<_> = scopes.iter().map(|scope| scope.name()).collect();
                Err(Error::forbidden("missing_scope", format!("This action needs the {} scope.", scope.name()))
                    .with(json!({ "required": scope.name(), "held": held })))
            }
            _ => Ok(()),
        }
    }
}

/// Resolves the bearer credential of a request, if it has a good one. It refuses nobody:
/// what a route demands, its handler asks for with an extractor.
pub async fn attach_actor(State(auth): State<AuthService>, mut request: Request, next: Next) -> Response {
    let header = request.headers().get(AUTHORIZATION).and_then(|value| value.to_str().ok());
    if let Some(bearer) = header.and_then(|header| header.strip_prefix("Bearer ")) {
        match auth.authenticate(bearer.trim()).await {
            Ok(Some(actor)) => {
                request.extensions_mut().insert(actor);
            }
            Ok(None) => {}
            Err(error) => return error.into_response(),
        }
    }
    next.run(request).await
}

/// The caller of a public route, when there is one.
pub struct MaybeActor(pub Option<Actor>);

impl MaybeActor {
    /// The account of a signed-in person. A token does not count.
    pub fn person(&self) -> Option<&str> {
        self.0.as_ref().filter(|actor| actor.session_id().is_some()).map(|actor| actor.account_id.as_str())
    }
}

impl FromRequestParts<AppState> for MaybeActor {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &AppState) -> Result<Self, Infallible> {
        Ok(Self(parts.extensions.get().cloned()))
    }
}

/// Any caller with a credential: a person or a token. Anybody else gets 401.
pub struct AnyActor(pub Actor);

impl FromRequestParts<AppState> for AnyActor {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, _: &AppState) -> Result<Self> {
        parts.extensions.get().cloned().map(Self).ok_or_else(Error::unauthorized)
    }
}

/// A signed-in person. A token gets 403: a leaked one must not mint itself a wider one or
/// delete a product.
pub struct Session(pub Actor);

impl FromRequestParts<AppState> for Session {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, app: &AppState) -> Result<Self> {
        let AnyActor(actor) = AnyActor::from_request_parts(parts, app).await?;
        if actor.session_id().is_none() {
            return Err(Error::forbidden("session_required", "This action needs a signed-in user, not an API token."));
        }
        Ok(Self(actor))
    }
}
