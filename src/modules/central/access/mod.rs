//! The access rules of a world or a realm: how they are stored, read from a request, and
//! decided. The routes are in `universe::access_routes`.

mod decision;
mod fields;
mod rules;

pub use decision::{AccessDecision, AccessQuestion, AccessRule};
pub use fields::{membership_type, rule, rules};
pub use rules::RuleTable;
