//! MCMultiverse: the routes under `/api/mcmultiverse`.
//!
//! One universe, so the pages and the equipment of an account are the same in every world
//! and on every server of the network.

use axum::Router;

use super::activity::{ActivityFamily, ActivityTables, activity_routes};
use super::universe::{
    self, PageFamily, PageTables, ParcelTable, PathNames, WorldGuard, delete_routes, page_routes, parcel_routes,
};
use crate::error::Result;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    universe::routes(universe::is_folder_name, WorldGuard::Session)
        .merge(page_routes::<Multiverse>(""))
        .merge(delete_routes::<Multiverse>())
        .merge(parcel_routes::<Multiverse>(WorldGuard::Session))
        .merge(activity_routes::<Multiverse>("mcmultiverse_item_parcels"))
}

struct Multiverse;

impl PageFamily for Multiverse {
    const TABLES: &'static PageTables = &PageTables {
        inventory: "mcmultiverse_account_inventory",
        enderchest: "mcmultiverse_account_enderchest",
        page_key: &["account_type", "account_uuid", "page_number"],
        equipment: "mcmultiverse_account_equipment",
        equipment_key: &["account_type", "account_uuid"],
        parcels: ParcelTable { name: "mcmultiverse_item_parcels", has_realms: false },
    };

    async fn realm(_: &AppState, _: &PathNames) -> Result<Option<String>> {
        Ok(None)
    }
}

impl ActivityFamily for Multiverse {
    const ACTIVITY: &'static ActivityTables = &ActivityTables {
        event: "mcmultiverse_activity_event",
        audit: "mcmultiverse_activity_audit",
        stay: "mcmultiverse_activity_stay",
        first: "mcmultiverse_activity_first",
        sample: "mcmultiverse_activity_sample",
        period: "mcmultiverse_activity_period",
        state: "mcmultiverse_activity_state",
        server: "mcmultiverse_activity_server",
        server_type: "mcmultiverse_activity_server_type",
        has_realms: false,
    };
}
