//! What MCMultiverse and MCRealm share: accounts, the session lock, worlds, chests,
//! names, memberships and access rules, and the pages each of them keeps in tables of its own.
//!
//! The rows of `universe_accounts` and the worlds are never deleted, so a row that was seen stays. Every write to a
//! row that may not be there yet is an upsert, because two servers save at the same time.

mod access_routes;
mod accounts;
mod chests;
mod contents;
mod membership_routes;
mod memberships;
mod name_routes;
mod names;
mod page_routes;
mod pages;
mod parcel_routes;
mod parcels;
mod path;
mod routes;
mod sessions;
mod world_guard;
mod worlds;

pub use access_routes::{AccessPlace, Place, access_routes};
pub use accounts::ensure_account;
pub use names::{MAX_NAME, is_name};
pub use page_routes::{PageFamily, delete_routes, page_routes};
pub use pages::PageTables;
pub use parcel_routes::parcel_routes;
pub use parcels::ParcelTable;
pub use path::PathNames;
pub use routes::{owner, routes};
pub use world_guard::WorldGuard;
pub use worlds::{is_folder_name, no_such_world, require_world};
