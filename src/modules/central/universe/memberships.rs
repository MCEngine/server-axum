//! The membership of an account, which access rules ask for.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::accounts::ensure_account;
use crate::db::{Db, Error, insert, sql};
use crate::modules::central::http::AccountKey;
use crate::util::clock::Timestamp;

/// A membership as it is stored, ended or not.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Membership {
    pub account_type: String,
    pub account_uuid: String,
    pub membership_type: String,
    /// When it ends, or nothing when it does not.
    pub expires_at: Option<Timestamp>,
    pub updated_at: Timestamp,
}

impl Membership {
    fn is_active(&self, now: Timestamp) -> bool {
        self.expires_at.is_none_or(|end| end > now)
    }

    /// The membership, and whether it counts now.
    pub fn view(&self, now: Timestamp) -> Value {
        let mut view = json!(self);
        view["active"] = self.is_active(now).into();
        view
    }
}

/// The membership type an account holds now.
pub async fn active_type(db: &Db, key: &AccountKey, now: Timestamp) -> Result<Option<String>, Error> {
    let held = find(db, key).await?.filter(|membership| membership.is_active(now));
    Ok(held.map(|membership| membership.membership_type))
}

pub async fn find(db: &Db, key: &AccountKey) -> Result<Option<Membership>, Error> {
    let membership = "select account_type, account_uuid, membership_type, expires_at, updated_at \
        from universe_account_membership where account_type = ? and account_uuid = ?";
    db.fetch_optional(sql(membership).bind(&key.account_type).bind(&key.account_uuid)).await
}

/// Writes the membership an account has from now on, and creates the account with it.
pub async fn put(db: &Db, key: &AccountKey, membership: &Membership) -> Result<(), Error> {
    let at = membership.updated_at;
    let row = insert("universe_account_membership")
        .set("account_type", &membership.account_type)
        .set("account_uuid", &membership.account_uuid)
        .set("membership_type", &membership.membership_type)
        .set("expires_at", membership.expires_at)
        .set("created_at", at)
        .set("updated_at", at)
        .or_update(&["account_type", "account_uuid"], &["membership_type", "expires_at", "updated_at"]);
    let tx = db.begin().await?;
    ensure_account(&tx, key, at).await?;
    tx.execute(row).await?;
    tx.commit().await
}

/// Ends the membership of an account. Answers false when it held none.
pub async fn clear(db: &Db, key: &AccountKey) -> Result<bool, Error> {
    let clear = sql("delete from universe_account_membership where account_type = ? and account_uuid = ?")
        .bind(&key.account_type)
        .bind(&key.account_uuid);
    Ok(db.execute(clear).await? > 0)
}
