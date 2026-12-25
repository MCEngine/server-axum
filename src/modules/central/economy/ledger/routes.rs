//! The actions of `POST /api/economy`.

use std::collections::BTreeSet;

use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};

use super::super::action;
use super::repository::{self, BalanceChange, LogEntry, Owner, Wallet};
use crate::db::Db;
use crate::error::{Error, Result};
use crate::http::{Fields, JsonBody};
use crate::modules::central::http::uuid;
use crate::state::AppState;

const ACTIONS: &[&str] =
    &["create_account", "get_account", "create_currency", "get_currencies", "get_wallet", "change_balances"];

/// The most changes, and the most log entries, of one request.
const MAX_ROWS: usize = 1000;

pub async fn handle(State(app): State<AppState>, body: JsonBody) -> Result<Json<Value>> {
    match action::named(&body) {
        "create_account" => create_account(&app, body.fields()).await,
        "get_account" => get_account(&app, body.fields()).await,
        "create_currency" => create_currency(&app, body.fields()).await,
        "get_currencies" => Ok(Json(json!({ "currencies": repository::currencies(&app.db).await? }))),
        "get_wallet" => get_wallet(&app, body.fields()).await,
        "change_balances" => change_balances(&app, body.fields()).await,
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

/// Applies every change and writes every log entry, or nothing. A repeated operation
/// changes nothing and answers the balances of now.
async fn change_balances(app: &AppState, mut fields: Fields<'_>) -> Result<Json<Value>> {
    let operation_id = uuid(fields.text("operation_id")).required();
    let changes = fields.field("changes").list().min(1).max(MAX_ROWS);
    let changes = changes.each(|item| item.object(balance_change).required()).required();
    let logs = fields.field("logs").list().max(MAX_ROWS);
    let logs = logs.each(|item| item.object(log_entry).required()).default(Vec::new());
    fields.finish()?;
    let currencies: BTreeSet<i64> = changes.iter().map(|change| change.currency_id).collect();
    for currency_id in currencies {
        require_currency(app, currency_id).await?;
    }

    let now = app.now();
    repository::forget_operations(&app.db, now.plus_days(-1)).await?;
    let tx = app.db.begin().await?;
    if !repository::add_operation(&tx, &operation_id, now).await? {
        drop(tx); // PostgreSQL reads nothing more in a transaction with a refused statement.
        return Ok(applied(wallets(&app.db, &changes).await?));
    }
    // Every request takes the rows in this order, so two of them never wait for each other.
    let mut in_order: Vec<&BalanceChange> = changes.iter().collect();
    in_order.sort_by_key(|change| (&change.owner, change.currency_id));
    for change in &in_order {
        repository::ensure_account(&tx, &change.owner, now).await?;
    }
    for change in &in_order {
        repository::open_wallet(&tx, &change.owner, change.currency_id, now).await?;
    }
    for change in &in_order {
        if !repository::change_wallet(&tx, change, now).await? {
            return Err(Error::conflict("balance_refused", "A balance would pass its limit, so nothing changed."));
        }
    }
    for entry in logs {
        repository::log(&tx, entry, now).await?;
    }
    // Read before the commit, so the answer is what this request wrote.
    let wallets = wallets(&tx, &changes).await?;
    tx.commit().await?;
    Ok(applied(wallets))
}

fn balance_change(fields: &mut Fields<'_>) -> BalanceChange {
    BalanceChange {
        owner: owner(fields),
        currency_id: fields.int("currency_id").required(),
        amount: fields.whole_number("amount").required(),
        is_set: fields.boolean("set").default(false),
        minimum: fields.whole_number("minimum").nullish().unwrap_or(0),
        maximum: fields.whole_number("maximum").nullish().unwrap_or(i64::MAX),
    }
}

fn log_entry(fields: &mut Fields<'_>) -> LogEntry {
    LogEntry {
        owner: owner(fields),
        scope: fields.text("scope").min(1).max(32).required(),
        currency_id: fields.int("currency_id").required(),
        amount: fields.whole_number("amount").required(),
        transaction_uuid: uuid(fields.text("transaction_uuid")).nullish(),
        reference_type: fields.text("reference_type").max(64).nullish(),
        reference_id: fields.text("reference_id").max(255).nullish(),
    }
}

/// The wallet of every change, in their order.
async fn wallets(db: &Db, changes: &[BalanceChange]) -> Result<Vec<Wallet>> {
    let mut wallets = Vec::with_capacity(changes.len());
    for change in changes {
        let wallet = repository::wallet(db, &change.owner, change.currency_id).await?;
        wallets.push(wallet.ok_or_else(missing_wallet)?);
    }
    Ok(wallets)
}

fn applied(wallets: Vec<Wallet>) -> Json<Value> {
    Json(json!({ "applied": true, "wallets": wallets }))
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
