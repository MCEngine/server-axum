//! Users and organizations, which share one namespace of handles.

mod repository;
mod service;
pub mod validation;
mod view;

use axum::Router;

use crate::state::AppState;

pub use repository::{
    AccountKind, AccountRecord, EmailRecord, MemberRecord, MembershipTier, OrgSettingsRecord, ProfilePatch,
};
pub use service::{IdentityService, NewAccount};
pub use validation::OrgRole;
pub use view::public_account;

pub fn routes() -> Router<AppState> {
    Router::new()
}
