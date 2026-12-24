//! `/v1/identities/{uuid}/cosmetics`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};

use super::repository::{self, Cosmetics};
use crate::error::Result;
use crate::http::{JsonBody, Params};
use crate::modules::central::http::uuid_param;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/identities/{uuid}/cosmetics", get(read).put(save))
}

async fn read(State(app): State<AppState>, Params(uuid): Params<String>) -> Result<Json<Cosmetics>> {
    Ok(Json(repository::read(&app.db, &uuid_param("uuid", &uuid)?).await?.unwrap_or_default()))
}

/// The plugin saves the skin and the aura in separate calls, each with only its own field.
async fn save(State(app): State<AppState>, Params(uuid): Params<String>, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let skin = fields.text("skin").patch();
    let aura = fields.text("aura").patch();
    fields.finish()?;
    repository::save(&app.db, &uuid_param("uuid", &uuid)?, skin, aura, app.now()).await?;
    Ok(StatusCode::NO_CONTENT)
}
