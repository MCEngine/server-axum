//! Users and organizations, which share one namespace of handles.

mod repository;
mod routes;
mod service;
pub mod validation;
mod view;

pub use repository::{
    AccountKind, AccountRecord, EmailRecord, MemberRecord, MembershipTier, OrgSettingsRecord, ProfilePatch,
};
pub use routes::routes;
pub use service::{IdentityService, NewAccount};
pub use validation::OrgRole;
pub use view::public_account;
