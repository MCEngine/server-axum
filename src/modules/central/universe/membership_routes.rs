//! `/accounts/{accountType}/{accountUuid}/membership`.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};

use super::memberships::{self, Membership};
use super::path::PathNames;
use crate::error::{Error, Result};
use crate::http::JsonBody;
use crate::modules::central::access::membership_type;
use crate::modules::central::http::AccountKey;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/accounts/{accountType}/{accountUuid}/membership", get(read).put(save).delete(clear))
}

async fn read(State(app): State<AppState>, path: PathNames) -> Result<Json<Value>> {
    let membership = memberships::find(&app.db, &path.account()?).await?;
    let membership =
        membership.ok_or_else(|| Error::not_found("membership_not_found", "This account holds no membership."))?;
    Ok(Json(json!({ "membership": membership.view(app.now()) })))
}

async fn save(State(app): State<AppState>, path: PathNames, body: JsonBody) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let membership_type = membership_type(fields.text("membership_type")).required();
    let expires_at = fields.text("expires_at").datetime().nullish();
    fields.strict();
    fields.finish()?;

    let (key, now) = (path.account()?, app.now());
    let AccountKey { account_type, account_uuid } = key.clone();
    let membership = Membership { account_type, account_uuid, membership_type, expires_at, updated_at: now };
    memberships::put(&app.db, &key, &membership).await?;
    Ok(Json(json!({ "membership": membership.view(now) })))
}

async fn clear(State(app): State<AppState>, path: PathNames) -> Result<Json<Value>> {
    let cleared = memberships::clear(&app.db, &path.account()?).await?;
    Ok(Json(json!({ "cleared": cleared })))
}
