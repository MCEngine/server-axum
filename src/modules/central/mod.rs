//! Central storage of the MCEngine family plugins, behind a key of its own.
//!
//! Each family lives at its own exact prefix and not under one shared parent: the released
//! plugins already call these paths, and one of them, `/v1`, sits beside the `/api/v1` of
//! this server.

pub mod access;
mod activity;
mod brain;
mod chat;
mod economy;
mod guard;
pub mod http;
mod identity;
pub mod keys;
mod mcachievement;
mod mcagents;
mod mcbackpack;
mod mclog;
mod mcmultiverse;
mod mcparty;
mod mcpass;
mod mcquest;
mod mcrealm;
mod mcstory;
mod membership;
mod packages;
mod plugin_log;
mod servers;
mod settings;
pub mod universe;

use axum::{Router, middleware};

use crate::http::no_route;
use crate::state::AppState;
use keys::CentralScope;

pub use guard::{CONTENT_SHA256_HEADER, CentralGuard};

/// Every family behind the guard with its scope.
pub fn routes(app: &AppState) -> Router<AppState> {
    let families = [
        ("/v1", CentralScope::Identity, identity::routes()),
        ("/api/economy", CentralScope::Economy, economy::routes()),
        ("/api/mcagents", CentralScope::Mcagents, brain::routes().merge(mcagents::routes())),
        ("/api/mcmembership", CentralScope::Mcmembership, membership::routes()),
        ("/api/mcagents-chat", CentralScope::McagentsChat, chat::routes()),
        ("/api/mcpackage", CentralScope::Mcpackage, packages::routes()),
        ("/api/mclog", CentralScope::Mclog, mclog::routes()),
        ("/api/mcstory", CentralScope::Mcstory, mcstory::routes()),
        ("/api/mcmultiverse", CentralScope::Mcmultiverse, mcmultiverse::routes()),
        ("/api/mcrealm", CentralScope::Mcrealm, mcrealm::routes()),
        ("/api/mcpass", CentralScope::Mcpass, mcpass::routes()),
        ("/api/mcbackpack", CentralScope::Mcbackpack, mcbackpack::routes()),
        ("/api/mcachievement", CentralScope::Mcachievement, mcachievement::routes()),
        ("/api/mcparty", CentralScope::Mcparty, mcparty::routes()),
        ("/api/mcquest", CentralScope::Mcquest, mcquest::routes()),
        ("/api/mclibs", CentralScope::Mclibs, settings::routes().merge(plugin_log::routes())),
    ];
    families.into_iter().fold(Router::new(), |routes, (prefix, scope, family)| {
        // Its own fallback keeps a wrong path behind the guard too.
        let guarded = middleware::from_fn_with_state((app.clone(), scope), guard::require_central_key);
        routes.nest(prefix, family.fallback(no_route).layer(guarded))
    })
}
