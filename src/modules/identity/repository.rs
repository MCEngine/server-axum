//! Every statement of the identity module. Each function runs on a database or inside a
//! transaction.

use serde::{Deserialize, Serialize};

use crate::db::{Db, Error, insert, sql, update};
use crate::util::clock::Timestamp;

use super::validation::OrgRole;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AccountKind {
    User,
    Org,
}

impl AccountKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Org => "org",
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct AccountRecord {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: AccountKind,
    pub status: String,
    pub handle: String,
    pub display_name: String,
    pub handle_changed_at: Option<Timestamp>,
    pub avatar_url: Option<String>,
    pub bio: Option<String>,
    pub created_at: Timestamp,
}

#[derive(Clone, Debug, Deserialize)]
pub struct EmailRecord {
    pub id: String,
    pub account_id: String,
    pub email: String,
    pub is_primary: bool,
    pub verified_at: Option<Timestamp>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MemberRecord {
    pub org_id: String,
    pub user_id: String,
    pub role: OrgRole,
    pub created_at: Timestamp,
}

/// What an organization pays for, which sets its limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MembershipTier {
    Free,
    Pro,
    Enterprise,
}

impl MembershipTier {
    pub fn name(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Pro => "pro",
            Self::Enterprise => "enterprise",
        }
    }

    pub fn quota_bytes(self) -> i64 {
        match self {
            Self::Free => 1_073_741_824,
            Self::Pro => 53_687_091_200,
            Self::Enterprise => 549_755_813_888,
        }
    }

    pub fn max_file_bytes(self) -> i64 {
        match self {
            Self::Free => 33_554_432,
            Self::Pro => 268_435_456,
            Self::Enterprise => 1_073_741_824,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct OrgSettingsRecord {
    pub org_id: String,
    pub membership_tier: MembershipTier,
    pub storage_quota_bytes: i64,
    pub storage_used_bytes: i64,
    pub max_file_bytes: i64,
}

/// A change of a profile: nothing leaves a value alone, `Some(None)` clears it.
#[derive(Clone, Debug, Default)]
pub struct ProfilePatch {
    pub display_name: Option<String>,
    pub bio: Option<Option<String>>,
    pub avatar_url: Option<Option<String>>,
}

const ACCOUNT: &str = "select accounts.id, accounts.type, accounts.status, account_profiles.handle, \
    account_profiles.display_name, account_profiles.handle_changed_at, account_profiles.avatar_url, \
    account_profiles.bio, accounts.created_at \
    from accounts inner join account_profiles on account_profiles.account_id = accounts.id";
const EMAIL: &str = "select id, account_id, email, is_primary, verified_at from account_emails";
const MEMBER: &str = "select org_id, user_id, role, created_at from org_members";

pub async fn find_account_by_handle(db: &Db, handle: &str) -> Result<Option<AccountRecord>, Error> {
    db.fetch_optional(sql(ACCOUNT).push(" where account_profiles.handle = ?").bind(handle)).await
}

pub async fn find_account(db: &Db, id: &str) -> Result<Option<AccountRecord>, Error> {
    db.fetch_optional(sql(ACCOUNT).push(" where accounts.id = ?").bind(id)).await
}

/// Whether an address keeps others from registering with it. One that an account only added
/// and never proved does not.
pub async fn email_is_held(db: &Db, email: &str) -> Result<bool, Error> {
    let held = sql(EMAIL).push(" where email = ? and (is_primary = ? or verified_at is not null)").bind(email);
    Ok(db.fetch_optional::<EmailRecord>(held.bind(true)).await?.is_some())
}

/// Takes an address from the account that added it and never proved it.
pub async fn release_unproven_email(db: &Db, email: &str) -> Result<(), Error> {
    let unproven = "delete from account_emails where email = ? and is_primary = ? and verified_at is null";
    db.execute(sql(unproven).bind(email).bind(false)).await.map(drop)
}

pub async fn email_exists(db: &Db, email: &str) -> Result<bool, Error> {
    Ok(db.fetch_optional::<EmailRecord>(sql(EMAIL).push(" where email = ?").bind(email)).await?.is_some())
}

/// An account and its profile. Run it in a transaction: without a profile an account has
/// no handle, and nothing can address it.
pub async fn insert_account(
    db: &Db,
    id: &str,
    kind: AccountKind,
    handle: &str,
    display_name: &str,
    at: Timestamp,
) -> Result<(), Error> {
    let account = insert("accounts").set("id", id).set("type", kind.name()).set("status", "active");
    db.execute(account.set("created_at", at).set("updated_at", at)).await?;
    let profile =
        insert("account_profiles").set("account_id", id).set("handle", handle).set("display_name", display_name);
    db.execute(profile.set("created_at", at).set("updated_at", at)).await?;
    Ok(())
}

pub async fn update_profile(db: &Db, account_id: &str, patch: ProfilePatch, at: Timestamp) -> Result<(), Error> {
    let change = update("account_profiles", sql("account_id = ?").bind(account_id))
        .set_some("display_name", patch.display_name)
        .set_some("bio", patch.bio)
        .set_some("avatar_url", patch.avatar_url)
        .set("updated_at", at);
    db.execute(change).await.map(drop)
}

/// Records the released handle and sets the new one. Run it in a transaction.
pub async fn replace_handle(
    db: &Db,
    history_id: &str,
    account_id: &str,
    from: &str,
    to: &str,
    at: Timestamp,
) -> Result<(), Error> {
    let history = insert("account_handle_history").set("id", history_id).set("account_id", account_id);
    db.execute(history.set("handle", from).set("released_at", at)).await?;
    let profile = update("account_profiles", sql("account_id = ?").bind(account_id));
    db.execute(profile.set("handle", to).set("handle_changed_at", at).set("updated_at", at)).await?;
    Ok(())
}

pub async fn list_emails(db: &Db, account_id: &str) -> Result<Vec<EmailRecord>, Error> {
    db.fetch_all(sql(EMAIL).push(" where account_id = ? order by created_at, id").bind(account_id)).await
}

pub async fn insert_email(
    db: &Db,
    id: &str,
    account_id: &str,
    email: &str,
    is_primary: bool,
    at: Timestamp,
) -> Result<(), Error> {
    let row = insert("account_emails").set("id", id).set("account_id", account_id).set("email", email);
    db.execute(row.set("is_primary", is_primary).set("created_at", at).set("updated_at", at)).await.map(drop)
}

pub async fn find_email(db: &Db, id: &str) -> Result<Option<EmailRecord>, Error> {
    db.fetch_optional(sql(EMAIL).push(" where id = ?").bind(id)).await
}

/// Demotes, then promotes: a unique index allows one primary address. Run it in a
/// transaction.
pub async fn set_primary_email(db: &Db, account_id: &str, email_id: &str, at: Timestamp) -> Result<(), Error> {
    let current = sql("account_id = ? and is_primary = ?").bind(account_id).bind(true);
    db.execute(update("account_emails", current).set("is_primary", false).set("updated_at", at)).await?;
    let next = sql("id = ?").bind(email_id);
    db.execute(update("account_emails", next).set("is_primary", true).set("updated_at", at)).await?;
    Ok(())
}

/// Deletes an address unless it is the primary one, and answers how many it deleted.
pub async fn delete_email(db: &Db, id: &str) -> Result<u64, Error> {
    db.execute(sql("delete from account_emails where id = ? and is_primary = ?").bind(id).bind(false)).await
}

pub async fn insert_org_settings(db: &Db, org_id: &str, tier: MembershipTier, at: Timestamp) -> Result<(), Error> {
    let row = insert("org_settings")
        .set("org_id", org_id)
        .set("membership_tier", tier.name())
        .set("storage_quota_bytes", tier.quota_bytes())
        .set("storage_used_bytes", 0)
        .set("max_file_bytes", tier.max_file_bytes())
        .set("created_at", at)
        .set("updated_at", at);
    db.execute(row).await.map(drop)
}

pub async fn find_org_settings(db: &Db, org_id: &str) -> Result<Option<OrgSettingsRecord>, Error> {
    let columns = "org_id, membership_tier, storage_quota_bytes, storage_used_bytes, max_file_bytes";
    db.fetch_optional(sql(format!("select {columns} from org_settings where org_id = ?")).bind(org_id)).await
}

pub async fn find_membership(db: &Db, org_id: &str, user_id: &str) -> Result<Option<MemberRecord>, Error> {
    db.fetch_optional(sql(MEMBER).push(" where org_id = ? and user_id = ?").bind(org_id).bind(user_id)).await
}

pub async fn list_members(db: &Db, org_id: &str) -> Result<Vec<MemberRecord>, Error> {
    db.fetch_all(sql(MEMBER).push(" where org_id = ? order by created_at").bind(org_id)).await
}

pub async fn list_orgs_of(db: &Db, user_id: &str) -> Result<Vec<MemberRecord>, Error> {
    db.fetch_all(sql(MEMBER).push(" where user_id = ? order by created_at").bind(user_id)).await
}

/// How many organizations a user owns. It locks the user until the transaction ends, so two
/// requests at once cannot both take the last place.
pub async fn count_owned_orgs(tx: &Db, user_id: &str, at: Timestamp) -> Result<i64, Error> {
    #[derive(Deserialize)]
    struct Row {
        owned: i64,
    }
    tx.execute(update("accounts", sql("id = ?").bind(user_id)).set("updated_at", at)).await?;
    let owned = sql("select count(*) as owned from org_members where user_id = ? and role = 'owner'").bind(user_id);
    Ok(tx.fetch_one::<Row>(owned).await?.owned)
}

pub async fn insert_member(
    db: &Db,
    org_id: &str,
    user_id: &str,
    role: OrgRole,
    invited_by: Option<&str>,
    at: Timestamp,
) -> Result<(), Error> {
    let row = insert("org_members").set("org_id", org_id).set("user_id", user_id).set("role", role.name());
    db.execute(row.set("invited_by", invited_by).set("created_at", at).set("updated_at", at)).await.map(drop)
}

/// Gives a role to a member who is not the owner. This and the two below answer how many
/// members they found, so that a transfer in the meantime never leaves an organization
/// without its one owner.
pub async fn set_role(db: &Db, org_id: &str, user_id: &str, role: OrgRole, at: Timestamp) -> Result<u64, Error> {
    let member = sql("org_id = ? and user_id = ? and role <> 'owner'").bind(org_id).bind(user_id);
    db.execute(update("org_members", member).set("role", role.name()).set("updated_at", at)).await
}

/// Makes the owner an admin. Run it in a transaction that names the next owner.
pub async fn demote_owner(db: &Db, org_id: &str, user_id: &str, at: Timestamp) -> Result<u64, Error> {
    let owner = sql("org_id = ? and user_id = ? and role = 'owner'").bind(org_id).bind(user_id);
    db.execute(update("org_members", owner).set("role", OrgRole::Admin.name()).set("updated_at", at)).await
}

pub async fn delete_member(db: &Db, org_id: &str, user_id: &str) -> Result<u64, Error> {
    let member = "delete from org_members where org_id = ? and user_id = ? and role <> 'owner'";
    db.execute(sql(member).bind(org_id).bind(user_id)).await
}
