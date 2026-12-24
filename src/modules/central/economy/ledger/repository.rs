//! Every statement behind MCEconomy.

use serde::{Deserialize, Serialize};

use super::super::action::money;
use crate::db::{Db, Error, insert, sql, update};
use crate::util::clock::Timestamp;

#[derive(Deserialize, Serialize)]
pub struct Account {
    account_type: String,
    account_uuid: String,
    created_at: Timestamp,
    updated_at: Timestamp,
}

#[derive(Deserialize, Serialize)]
pub struct Currency {
    id: i64,
    system_code: String,
    display_name: String,
    is_transferable: bool,
    created_at: Timestamp,
    updated_at: Timestamp,
}

#[derive(Deserialize, Serialize)]
pub struct Wallet {
    account_type: String,
    account_uuid: String,
    currency_id: i64,
    #[serde(serialize_with = "money")]
    amount: i64,
    created_at: Timestamp,
    updated_at: Timestamp,
}

pub struct Owner {
    pub account_type: String,
    pub account_uuid: String,
}

pub struct LogEntry {
    pub owner: Owner,
    pub scope: String,
    pub currency_id: i64,
    pub amount: i64,
    pub transaction_uuid: Option<String>,
    pub reference_type: Option<String>,
    pub reference_id: Option<String>,
}

const ACCOUNT: &str = "select account_type, account_uuid, created_at, updated_at from mceconomy_accounts";
const CURRENCY: &str =
    "select id, system_code, display_name, is_transferable, created_at, updated_at from mceconomy_currencies";
const WALLET: &str =
    "select account_type, account_uuid, currency_id, amount, created_at, updated_at from mceconomy_wallets";
const WALLET_KEY: &[&str] = &["account_type", "account_uuid", "currency_id"];

/// Creates an account that is new, and leaves another one alone.
pub async fn ensure_account(db: &Db, owner: &Owner, at: Timestamp) -> Result<(), Error> {
    let row = insert("mceconomy_accounts")
        .set("account_type", &owner.account_type)
        .set("account_uuid", &owner.account_uuid)
        .set("created_at", at)
        .set("updated_at", at)
        .or_ignore(&["account_type", "account_uuid"]);
    db.execute(row).await.map(drop)
}

pub async fn account(db: &Db, owner: &Owner) -> Result<Option<Account>, Error> {
    let query = sql(ACCOUNT)
        .push(" where account_type = ? and account_uuid = ?")
        .bind(&owner.account_type)
        .bind(&owner.account_uuid);
    db.fetch_optional(query).await
}

/// Registers a currency, or updates the name and the flag of one that exists. The update
/// comes first, because an insert that ends in one still uses up a number.
pub async fn save_currency(
    db: &Db,
    code: &str,
    name: &str,
    transferable: bool,
    at: Timestamp,
) -> Result<Currency, Error> {
    let change = update("mceconomy_currencies", sql("system_code = ?").bind(code))
        .set("display_name", name)
        .set("is_transferable", transferable)
        .set("updated_at", at);
    if db.execute(change).await? == 0 {
        let row = insert("mceconomy_currencies")
            .set("system_code", code)
            .set("display_name", name)
            .set("is_transferable", transferable)
            .set("created_at", at)
            .set("updated_at", at)
            .or_update(&["system_code"], &["display_name", "is_transferable", "updated_at"]);
        db.execute(row).await?;
    }
    db.fetch_one(sql(CURRENCY).push(" where system_code = ?").bind(code)).await
}

pub async fn currencies(db: &Db) -> Result<Vec<Currency>, Error> {
    db.fetch_all(sql(CURRENCY).push(" order by id")).await
}

pub async fn currency_exists(db: &Db, id: i64) -> Result<bool, Error> {
    let found: Option<Currency> = db.fetch_optional(sql(CURRENCY).push(" where id = ?").bind(id)).await?;
    Ok(found.is_some())
}

pub async fn wallet(db: &Db, owner: &Owner, currency_id: i64) -> Result<Option<Wallet>, Error> {
    let query = sql(WALLET)
        .push(" where account_type = ? and account_uuid = ? and currency_id = ?")
        .bind(&owner.account_type)
        .bind(&owner.account_uuid)
        .bind(currency_id);
    db.fetch_optional(query).await
}

/// Opens a wallet at zero, and leaves one that exists alone, whatever it holds.
pub async fn open_wallet(db: &Db, owner: &Owner, currency_id: i64, at: Timestamp) -> Result<(), Error> {
    db.execute(wallet_row(owner, currency_id, 0, at).or_ignore(WALLET_KEY)).await.map(drop)
}

/// Writes a balance in one statement, whether the wallet exists or not.
pub async fn write_wallet(db: &Db, owner: &Owner, currency_id: i64, amount: i64, at: Timestamp) -> Result<(), Error> {
    let row = wallet_row(owner, currency_id, amount, at).or_update(WALLET_KEY, &["amount", "updated_at"]);
    db.execute(row).await.map(drop)
}

fn wallet_row(owner: &Owner, currency_id: i64, amount: i64, at: Timestamp) -> crate::db::Insert {
    insert("mceconomy_wallets")
        .set("account_type", &owner.account_type)
        .set("account_uuid", &owner.account_uuid)
        .set("currency_id", currency_id)
        .set("amount", amount)
        .set("created_at", at)
        .set("updated_at", at)
}

pub async fn log(db: &Db, entry: LogEntry, at: Timestamp) -> Result<(), Error> {
    let row = insert("mceconomy_logs")
        .set("account_type", entry.owner.account_type)
        .set("account_uuid", entry.owner.account_uuid)
        .set("scope", entry.scope)
        .set("currency_id", entry.currency_id)
        .set("amount", entry.amount)
        .set("transaction_uuid", entry.transaction_uuid)
        .set("reference_type", entry.reference_type)
        .set("reference_id", entry.reference_id)
        .set("created_at", at);
    db.execute(row).await.map(drop)
}
