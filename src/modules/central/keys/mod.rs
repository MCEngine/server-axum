//! The keys a game server calls the central routes with.

mod authenticator;
mod key_material;
mod replay_guard;
mod repository;
mod scopes;
mod service;
mod signature;

pub use authenticator::{CentralAuthenticator, CentralCaller, ClaimedKey, PresentedRequest};
pub use key_material::KeyMaterial;
pub use repository::ApiKeyRecord;
pub use scopes::{CentralScope, EVERY_SCOPE, grants, parse_scopes};
pub use service::{ApiKeyService, IssuedKey};
pub use signature::{SIGNATURE_SCHEME, SignedRequest, sign_request};
