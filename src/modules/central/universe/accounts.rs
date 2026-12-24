//! The accounts every central family keys its data by.

use crate::db::{Db, Error, insert};
use crate::modules::central::http::AccountKey;
use crate::util::clock::Timestamp;

const KEY: &[&str] = &["account_type", "account_uuid"];

/// Adds an account with its default page limits when it is missing, and holds its row until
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
