//! The actions of `POST /api/economy`.

use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};

use super::super::action;
use super::repository::{self, LogEntry, Owner, Wallet};
use crate::error::{Error, Result};
use crate::http::{Fields, JsonBody};
use crate::modules::central::http::uuid;
use crate::state::AppState;

const ACTIONS: &[&str] =
    &["create_account", "get_account", "create_currency", "get_currencies", "get_wallet", "set_wallet", "insert_log"];

pub async fn handle(State(app): State<AppState>, body: JsonBody) -> Result<Json<Value>> {
    match action::named(&body) {
        "create_account" => create_account(&app, body.fields()).await,
        "get_account" => get_account(&app, body.fields()).await,
        "create_currency" => create_currency(&app, body.fields()).await,
        "get_currencies" => Ok(Json(json!({ "currencies": repository::currencies(&app.db).await? }))),
        "get_wallet" => get_wallet(&app, body.fields()).await,
        "set_wallet" => set_wallet(&app, body.fields()).await,
        "insert_log" => insert_log(&app, body.fields()).await,
        _ => Err(action::unknown(&body, ACTIONS)),
    }
}

fn owner(fields: &mut Fields<'_>) -> Owner {
    Owner {
        account_type: fields.text("account_type").trim().min(1).max(50).required(),
        account_uuid: uuid(fields.text("account_uuid")).required(),
    }
}

async fn create_account(app: &AppState, mut fields: Fields<'_>) -> Result<Json<Value>> {
    let owner = owner(&mut fields);
    fields.finish()?;
    repository::ensure_account(&app.db, &owner, app.now()).await?;
    Ok(Json(json!({ "account": repository::account(&app.db, &owner).await? })))
}

async fn get_account(app: &AppState, mut fields: Fields<'_>) -> Result<Json<Value>> {
    let owner = owner(&mut fields);
    fields.finish()?;
    Ok(Json(json!({ "account": repository::account(&app.db, &owner).await? })))
}

async fn create_currency(app: &AppState, mut fields: Fields<'_>) -> Result<Json<Value>> {
    let code = fields.text("system_code").min(1).max(64).required();
    let name = fields.text("display_name").min(1).max(255).required();
    let transferable = fields.boolean("is_transferable").default(true);
    fields.finish()?;
    let currency = repository::save_currency(&app.db, &code, &name, transferable, app.now()).await?;
    Ok(Json(json!({ "currency": currency })))
}

/// The wallet, opened at zero (with its account) the first time it is asked for.
async fn get_wallet(app: &AppState, mut fields: Fields<'_>) -> Result<Json<Value>> {
    let owner = owner(&mut fields);
    let currency_id = fields.int("currency_id").required();
    fields.finish()?;
    require_currency(app, currency_id).await?;
    if let Some(wallet) = repository::wallet(&app.db, &owner, currency_id).await? {
        return Ok(answer(&wallet));
    }

    let (tx, now) = (app.db.begin().await?, app.now());
    repository::ensure_account(&tx, &owner, now).await?;
    repository::open_wallet(&tx, &owner, currency_id, now).await?;
    let wallet = repository::wallet(&tx, &owner, currency_id).await?.ok_or_else(missing_wallet)?;
    tx.commit().await?;
    Ok(answer(&wallet))
}

async fn set_wallet(app: &AppState, mut fields: Fields<'_>) -> Result<Json<Value>> {
    let owner = owner(&mut fields);
    let currency_id = fields.int("currency_id").required();
    let amount = fields.whole_number("amount").required();
    fields.finish()?;
    require_currency(app, currency_id).await?;

    let (tx, now) = (app.db.begin().await?, app.now());
    repository::ensure_account(&tx, &owner, now).await?;
    repository::write_wallet(&tx, &owner, currency_id, amount, now).await?;
    // Read before the commit, so the answer is the balance this request wrote.
    let wallet = repository::wallet(&tx, &owner, currency_id).await?.ok_or_else(missing_wallet)?;
    tx.commit().await?;
    Ok(answer(&wallet))
}

async fn insert_log(app: &AppState, mut fields: Fields<'_>) -> Result<Json<Value>> {
    let entry = LogEntry {
        owner: owner(&mut fields),
        scope: fields.text("scope").min(1).max(32).required(),
        currency_id: fields.int("currency_id").required(),
        amount: fields.whole_number("amount").required(),
        transaction_uuid: uuid(fields.text("transaction_uuid")).nullish(),
        reference_type: fields.text("reference_type").max(64).nullish(),
        reference_id: fields.text("reference_id").max(255).nullish(),
    };
    fields.finish()?;
    repository::log(&app.db, entry, app.now()).await?;
    Ok(Json(json!({ "success": true })))
}

async fn require_currency(app: &AppState, id: i64) -> Result<()> {
    if repository::currency_exists(&app.db, id).await? {
        return Ok(());
    }
    Err(Error::not_found("currency_not_found", format!("No currency {id}.")))
}

fn answer(wallet: &Wallet) -> Json<Value> {
    Json(json!({ "wallet": wallet }))
}

fn missing_wallet() -> Error {
    Error::internal("a wallet is missing right after it was written")
}
