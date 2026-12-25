//! The unique names of accounts, which people type to find one. Everything is stored under
//! the type and the UUID of an account, never under its name.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use super::accounts::ensure_account;
use crate::db::{Db, Error, insert, is_unique_violation, sql};
use crate::error::Error as ApiError;
use crate::modules::central::http::AccountKey;
use crate::util::clock::Timestamp;

pub const MAX_NAME: usize = 32;
const PLAYER: &str = "player";

static CHOSEN: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[a-z0-9]+(-[a-z0-9]+)*$").expect("a pattern"));

#[derive(Debug, Serialize, Deserialize)]
pub struct AccountName {
    pub account_type: String,
    pub account_uuid: String,
    pub name: String,
}

/// Whether a text is a name in the form it is stored: for a player the Minecraft name in
/// lower case, for any other account `a-z`, `0-9` and single `-` between them.
pub fn is_name(account_type: &str, name: &str) -> bool {
    let is_lower = !name.is_empty() && name.chars().count() <= MAX_NAME && name.to_lowercase() == name;
    is_lower && if account_type == PLAYER { name.trim() == name } else { CHOSEN.is_match(name) }
}

pub async fn find(db: &Db, account_type: &str, name: &str) -> Result<Option<AccountName>, Error> {
    let by_name = sql("select account_type, account_uuid, name from universe_account_names")
        .push(" where account_type = ? and name = ?");
    db.fetch_optional(by_name.bind(account_type).bind(name)).await
}

pub async fn of_account(db: &Db, key: &AccountKey) -> Result<Option<AccountName>, Error> {
    let by_account = sql("select account_type, account_uuid, name from universe_account_names")
        .push(" where account_type = ? and account_uuid = ?");
    db.fetch_optional(by_account.bind(&key.account_type).bind(&key.account_uuid)).await
}

/// The accounts of a type whose name has `part` in it, by name.
pub async fn search(db: &Db, account_type: &str, part: &str, limit: i64) -> Result<Vec<AccountName>, Error> {
    let part = part.replace('!', "!!").replace('%', "!%").replace('_', "!_");
    let names = sql("select account_type, account_uuid, name from universe_account_names")
        .push(" where account_type = ? and name like ? escape '!' order by name limit ?");
    db.fetch_all(names.bind(account_type).bind(format!("%{part}%")).bind(limit)).await
}

/// Names an account and creates it when it is missing. A player takes the name from an
/// older player who had it, because Minecraft gave it to them.
pub async fn put(db: &Db, key: &AccountKey, name: &str, at: Timestamp) -> Result<(), ApiError> {
    if of_account(db, key).await?.is_some_and(|stored| stored.name == name) {
        return Ok(());
    }
    let tx = db.begin().await?;
    ensure_account(&tx, key, at).await?;
    if key.account_type == PLAYER {
        let older = sql("delete from universe_account_names where account_type = ? and name = ?");
        tx.execute(older.bind(&key.account_type).bind(name)).await?;
    }
    clear(&tx, key).await?;
    let row = insert("universe_account_names")
        .set("account_type", &key.account_type)
        .set("account_uuid", &key.account_uuid)
        .set("name", name)
        .set("created_at", at);
    match tx.execute(row).await {
        Err(error) if is_unique_violation(&error) => {
            Err(ApiError::conflict("name_taken", "Another account of this type has the name."))
        }
        Err(error) => Err(error.into()),
        Ok(_) => Ok(tx.commit().await?),
    }
}

/// Takes the name of an account away. Answers false when it had none.
pub async fn clear(db: &Db, key: &AccountKey) -> Result<bool, Error> {
    let clear = sql("delete from universe_account_names where account_type = ? and account_uuid = ?");
    Ok(db.execute(clear.bind(&key.account_type).bind(&key.account_uuid)).await? > 0)
}

#[cfg(test)]
mod tests {
    use super::is_name;

    #[test]
    fn tells_a_stored_name_from_other_text() {
        for (kind, name) in [("party", "the-boys-2"), ("player", "steve_01"), ("player", ".bedrock")] {
            assert!(is_name(kind, name), "{name}");
        }
        for (kind, name) in
            [("party", "The-boys"), ("party", "a_b"), ("party", "a--b"), ("party", ""), ("player", "Steve")]
        {
            assert!(!is_name(kind, name), "{name}");
        }
        assert!(!is_name("party", &"a".repeat(33)));
    }
}
