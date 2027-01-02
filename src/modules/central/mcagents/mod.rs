//! What MCAgents stores: AI platforms and their models, the key, the mode and
//! the model of every kind of work of each account, and saved prompts.
//!
//! The client reads a 404 as "none" and any other failure as one, so a lookup that finds
//! nothing is always a 404.

mod accounts;
mod modalities;
mod platforms;
mod prompts;

use axum::Router;

use crate::http::{Fields, Validated};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .merge(platforms::routes())
        .merge(accounts::routes())
        .merge(modalities::routes())
        .merge(prompts::routes())
}

/// Whose key, model or prompt it is.
struct Owner {
    account_type: String,
    account_uuid: String,
}

fn owner(fields: &mut Fields<'_>) -> Owner {
    Owner {
        account_type: fields.text("account_type").trim().min(1).max(50).required(),
        account_uuid: fields.text("account_uuid").trim().min(1).max(64).required(),
    }
}

/// The number of a platform, in a body or a query string.
fn platform_id(field: Validated<'_, i64>) -> i64 {
    field.positive().required()
}

fn model_id(fields: &mut Fields<'_>) -> String {
    fields.text("model_id").trim().min(1).max(255).required()
}
