//! Puts the routes together. It never listens: that is `src/main.rs`.

use axum::{Router, middleware};

use crate::http::serve_with;
use crate::modules::{audit, auth, central, fleet, identity, news, product, source};
use crate::routes::{health, meta};
use crate::state::AppState;

/// Every route of the server.
///
/// The actor is resolved before any route under `/api/v1` runs, and refused by none of
/// them: several routes are public, so each one asks for what it needs. Health is not
/// under `/api/v1`: who probes it should not have to follow the API version.
pub fn app(state: AppState) -> Router {
    let api = Router::new()
        .merge(meta::routes())
        .merge(auth::routes())
        .merge(identity::routes())
        .merge(news::routes())
        .merge(product::routes())
        .merge(fleet::routes())
        .merge(audit::routes())
        .merge(source::routes())
        .layer(middleware::from_fn_with_state(state.clone(), auth::attach_actor));
    let routes = Router::new().merge(health::routes()).nest("/api/v1", api).merge(central::routes(&state));
    serve_with(routes.with_state(state.clone()), state.logger.clone(), state.config.trusted_proxy_hops)
}
