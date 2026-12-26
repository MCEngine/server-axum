//! The routes that find accounts by their unique name and give them one.

use axum::extract::State;
use axum::routing::{get, put};
use axum::{Json, Router};
use serde_json::{Value, json};

use super::names::{self, AccountName, MAX_NAME, is_name};
use super::path::PathNames;
use crate::error::{Error, Result};
use crate::http::{JsonBody, Query};
use crate::modules::central::http::account_type;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/account-names", get(search))
        .route("/account-names/{accountType}/{name}", get(find))
        .route("/accounts/{accountType}/{accountUuid}/name", put(save).get(read).delete(clear))
}

async fn search(State(app): State<AppState>, query: Query) -> Result<Json<Value>> {
    let mut fields = query.fields();
    let account_type = account_type(fields.text("account_type")).required();
    let part = fields.text("name").max(MAX_NAME).default(String::new());
    let limit = fields.query_int("limit").min(1).max(100).default(100);
    fields.strict();
    fields.finish()?;
    Ok(Json(json!({ "accounts": names::search(&app.db, &account_type, &part, limit).await? })))
}

async fn find(State(app): State<AppState>, path: PathNames) -> Result<Json<Value>> {
    shown(names::find(&app.db, path.text("accountType"), path.text("name")).await?)
}

async fn read(State(app): State<AppState>, path: PathNames) -> Result<Json<Value>> {
    shown(names::of_account(&app.db, &path.account()?).await?)
}

fn shown(name: Option<AccountName>) -> Result<Json<Value>> {
    let name = name.ok_or_else(|| Error::not_found("name_not_found", "No account has this name."))?;
    Ok(Json(json!({ "account": name })))
}

async fn save(State(app): State<AppState>, path: PathNames, body: JsonBody) -> Result<Json<Value>> {
    let account = path.account()?;
    let mut fields = body.fields();
    let rule = "Not a name: 1 to 32 characters, a-z, 0-9 and single - between them.";
    let name = fields.text("name").check(|name| is_name(&account.account_type, name), rule).required();
    fields.strict();
    fields.finish()?;
    names::put(&app.db, &account, &name, app.now()).await?;
    Ok(Json(json!({ "name": name })))
}

async fn clear(State(app): State<AppState>, path: PathNames) -> Result<Json<Value>> {
    Ok(Json(json!({ "cleared": names::clear(&app.db, &path.account()?).await? })))
}
