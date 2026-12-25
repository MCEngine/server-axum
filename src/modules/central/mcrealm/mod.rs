//! MCRealm: the routes under `/api/mcrealm`.
//!
//! What it shares with MCMultiverse, and what is its own: realms, the pages an account has
//! in each of them, the instances of a network, and the bundles their worlds travel in.

mod bundles;
mod instances;
mod realm_types;
mod realms;
mod routes;

use axum::Router;

pub use instances::leases;

use super::universe;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    universe::routes().merge(routes::routes()).merge(instances::routes()).merge(bundles::routes())
}
