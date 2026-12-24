//! MCEconomy, MCEconomyMarket and MCEconomySlayerRewards: one endpoint each, the operation
//! named by an `action` field, as their released clients send it.

mod action;
mod ledger;
mod market;
mod slayer_rewards;

use axum::Router;
use axum::routing::post;

use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", post(ledger::handle))
        .route("/market", post(market::handle))
        .route("/slayerrewards", post(slayer_rewards::handle))
}
