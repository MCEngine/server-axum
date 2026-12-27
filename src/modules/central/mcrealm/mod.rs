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

use super::activity::{ActivityFamily, ActivityTables, activity_routes};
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
        .merge(activity_routes::<Realms>("mcrealm_item_parcels"))
}

/// The activity of MCRealm.
struct Realms;

impl ActivityFamily for Realms {
    const ACTIVITY: &'static ActivityTables = &ActivityTables {
        event: "mcrealm_activity_event",
        audit: "mcrealm_activity_audit",
        stay: "mcrealm_activity_stay",
        first: "mcrealm_activity_first",
        sample: "mcrealm_activity_sample",
        period: "mcrealm_activity_period",
        state: "mcrealm_activity_state",
        server: "mcrealm_activity_server",
        server_type: "mcrealm_activity_server_type",
        has_realms: true,
    };
}
