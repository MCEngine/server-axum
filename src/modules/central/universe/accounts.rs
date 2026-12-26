//! Accounts and their limits.

use serde::{Deserialize, Serialize};

use crate::db::{Db, Error, insert, sql, update};
use crate::modules::central::http::AccountKey;
use crate::util::clock::Timestamp;

const KEY: &[&str] = &["account_type", "account_uuid"];

/// An account with its limits, as the routes show it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Account {
    pub account_type: String,
    pub account_uuid: String,
    pub inventory_page_limit: i64,
    pub enderchest_page_limit: i64,
    pub personal_world_limit: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// The highest number of personal worlds of one account.
pub const MAX_PERSONAL_WORLDS: i64 = 1000;

pub struct Limits {
    pub inventory: Option<i64>,
    pub enderchest: Option<i64>,
    pub personal_worlds: Option<i64>,
}

/// Adds an account with its default limits when it is missing, and holds its row until
/// the transaction ends, so two writers of the same account take turns. Run it in a
/// transaction.
pub async fn ensure_account(db: &Db, key: &AccountKey, at: Timestamp) -> Result<(), Error> {
    let row = |table| {
        insert(table)
            .set("account_type", &key.account_type)
            .set("account_uuid", &key.account_uuid)
            .set("created_at", at)
            .set("updated_at", at)
    };
    // Writing the key over itself changes nothing and locks a row that is already there.
    db.execute(row("universe_accounts").or_update(KEY, &["account_uuid"])).await?;
    db.execute(row("universe_account_property").or_ignore(KEY)).await?;
    Ok(())
}

/// The account, and whether it was created for this request.
pub async fn put(db: &Db, key: &AccountKey, at: Timestamp) -> Result<(bool, Account), Error> {
    if let Some(account) = find(db, key).await? {
        return Ok((false, account));
    }
    let tx = db.begin().await?;
    ensure_account(&tx, key, at).await?;
    tx.commit().await?;
    Ok((true, find(db, key).await?.ok_or(Error::RowNotFound)?))
}

pub async fn find(db: &Db, key: &AccountKey) -> Result<Option<Account>, Error> {
    let account = "select a.account_type, a.account_uuid, p.inventory_page_limit, p.enderchest_page_limit, \
        p.personal_world_limit, \
        a.created_at, p.updated_at from universe_accounts a join universe_account_property p \
        on p.account_type = a.account_type and p.account_uuid = a.account_uuid \
        where a.account_type = ? and a.account_uuid = ?";
    db.fetch_optional(sql(account).bind(&key.account_type).bind(&key.account_uuid)).await
}

/// Changes the given limits. Answers nothing without the account.
pub async fn set_limits(db: &Db, key: &AccountKey, limits: Limits, at: Timestamp) -> Result<Option<Account>, Error> {
    let account = sql("account_type = ? and account_uuid = ?").bind(&key.account_type).bind(&key.account_uuid);
    let change = update("universe_account_property", account)
        .set_some("inventory_page_limit", limits.inventory)
        .set_some("enderchest_page_limit", limits.enderchest)
        .set_some("personal_world_limit", limits.personal_worlds)
        .set("updated_at", at);
    db.execute(change).await?;
    find(db, key).await
}

/// Raises the number of personal worlds in one statement, so two rewards at once both count.
/// Creates the account of a player who never joined. The limit stops at [`MAX_PERSONAL_WORLDS`].
pub async fn add_personal_worlds(db: &Db, key: &AccountKey, amount: i64, at: Timestamp) -> Result<Account, Error> {
    let raised = sql("case when personal_world_limit + ? > ? then ? else personal_world_limit + ? end")
        .bind(amount)
        .bind(MAX_PERSONAL_WORLDS)
        .bind(MAX_PERSONAL_WORLDS)
        .bind(amount);
    let account = sql("account_type = ? and account_uuid = ?").bind(&key.account_type).bind(&key.account_uuid);
    let tx = db.begin().await?;
    ensure_account(&tx, key, at).await?;
    let change = update("universe_account_property", account).set_to("personal_world_limit", raised);
    tx.execute(change.set("updated_at", at)).await?;
    tx.commit().await?;
    find(db, key).await?.ok_or(Error::RowNotFound)
}
