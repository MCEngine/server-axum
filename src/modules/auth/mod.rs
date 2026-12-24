//! Credentials: passwords, sessions, linked identities and API tokens.

mod actor;
mod demo;
mod password;
mod repository;
mod service;
mod tokens;

use axum::Router;

use crate::state::AppState;

pub use actor::{Actor, AnyActor, Credential, MaybeActor, Session, attach_actor};
pub use demo::seed_demo_account;
pub use password::{hash_password, verify_password};
pub use repository::{ApiTokenRecord, IdentityProvider, SessionRecord};
pub use service::{AuthService, Device, IssuedSession, NewApiToken, Registration};
pub use tokens::Scope;

pub fn routes() -> Router<AppState> {
    Router::new()
}
