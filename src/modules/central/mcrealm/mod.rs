//! MCRealm: the routes under `/api/mcrealm`.
//!
//! What it shares with MCMultiverse, and what is its own: realms with
//! their universes, the pages an account has in each realm, the instances of a network, and the bundles their worlds travel in.

mod bundles;
mod instances;
mod realm_types;
mod realms;
mod routes;
mod universes;

use axum::Router;

pub use instances::leases;

use super::universe::{self, WorldGuard};
use crate::state::AppState;

/// A name of `/api/mcrealm` is a path of folders, such as `realms/season/main/farm`.
fn is_world_folder(name: &str) -> bool {
    name.split('/').all(universe::is_folder_name)
}

pub fn routes() -> Router<AppState> {
    universe::routes(is_world_folder, WorldGuard::Lease)
        .merge(routes::routes())
        .merge(instances::routes())
        .merge(bundles::routes())
}
