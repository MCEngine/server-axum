//! What may happen to an account, and what may not.

use axum::extract::FromRef;
use serde_json::json;

use super::repository::{
    self, AccountKind, AccountRecord, EmailRecord, MemberRecord, MembershipTier, OrgSettingsRecord, ProfilePatch,
};
use super::validation::{COOLDOWN_DAYS, OrgRole, is_handle, is_reserved_handle};
use crate::db::{self, Db};
use crate::error::{Error, Result};
use crate::state::AppState;
use crate::util::clock::Timestamp;
use crate::util::ids::ulid;

const MAX_OWNED_ORGS: i64 = 5;
const MAX_EMAILS: usize = 5;

#[derive(Clone)]
pub struct IdentityService(AppState);

impl FromRef<AppState> for IdentityService {
    fn from_ref(app: &AppState) -> Self {
        Self(app.clone())
    }
}

pub struct NewAccount {
    pub handle: String,
    pub display_name: String,
    pub email: String,
}

fn no_such_account() -> Error {
    Error::not_found("account_not_found", "No such account.")
}

fn no_such_email() -> Error {
    Error::not_found("email_not_found", "No such email address.")
}

fn email_taken() -> Error {
    Error::conflict("email_taken", "That email address is already in use.")
}

fn email_is_primary() -> Error {
    Error::bad_request("email_is_primary", "Make another address primary before removing this one.")
}

fn not_the_owner() -> Error {
    Error::forbidden("not_the_owner", "Only the owner can transfer ownership.")
}

/// Each organization has storage of its own, so without a limit one account fills the disk.
async fn assert_may_own_another(tx: &Db, user_id: &str, at: Timestamp) -> Result<()> {
    if repository::count_owned_orgs(tx, user_id, at).await? < MAX_OWNED_ORGS {
        return Ok(());
    }
    let message = format!("One user owns at most {MAX_OWNED_ORGS} organizations.");
    Err(Error::conflict("too_many_orgs", message))
}

/// Fails when a change of a member found nobody, because the member left or became the
/// owner since it was looked at.
fn member_found(rows: u64) -> Result<()> {
    if rows > 0 {
        return Ok(());
    }
    Err(Error::conflict("membership_changed", "This membership was changed by somebody else. Try again."))
}

fn handle_taken(handle: &str) -> Error {
    Error::conflict("handle_taken", format!("The handle \"{handle}\" is already in use."))
}

/// Another request took the handle after it was checked.
fn lost_handle(error: db::Error, handle: &str) -> Error {
    if db::is_unique_violation(&error) { handle_taken(handle) } else { error.into() }
}

/// Another request took the address after it was checked.
fn lost_email(error: db::Error) -> Error {
    if db::is_unique_violation(&error) { email_taken() } else { error.into() }
}

impl IdentityService {
    /// Refuses a registration whose handle or address somebody has.
    pub async fn assert_user_available(&self, new: &NewAccount) -> Result<()> {
        self.assert_handle_available(&new.handle).await?;
        if repository::email_is_held(&self.0.db, &new.email).await? {
            return Err(email_taken());
        }
        Ok(())
    }

    /// Creates a user with a primary address and answers its id. Run it in the transaction
    /// that also gives the user a way to sign in.
    pub async fn create_user(tx: &Db, new: &NewAccount, at: Timestamp) -> Result<String> {
        let id = ulid();
        repository::insert_account(tx, &id, AccountKind::User, &new.handle, &new.display_name, at)
            .await
            .map_err(|error| lost_handle(error, &new.handle))?;
        repository::release_unproven_email(tx, &new.email).await?;
        repository::insert_email(tx, &ulid(), &id, &new.email, true, at).await.map_err(lost_email)?;
        Ok(id)
    }

    pub async fn create_org(&self, handle: &str, display_name: &str, owner_id: &str) -> Result<AccountRecord> {
        if self.require_account(owner_id).await?.kind == AccountKind::Org {
            return Err(Error::bad_request("invalid_owner", "An organization cannot own another organization."));
        }
        self.assert_handle_available(handle).await?;
        let (id, at) = (ulid(), self.0.now());
        let tx = self.0.db.begin().await?;
        assert_may_own_another(&tx, owner_id, at).await?;
        repository::insert_account(&tx, &id, AccountKind::Org, handle, display_name, at)
            .await
            .map_err(|error| lost_handle(error, handle))?;
        repository::insert_member(&tx, &id, owner_id, OrgRole::Owner, None, at).await?;
        repository::insert_org_settings(&tx, &id, MembershipTier::Free, at).await?;
        tx.commit().await?;
        self.require_account(&id).await
    }

    /// An account by the handle in a path. A text that is no handle names nobody.
    pub async fn by_handle(&self, handle: &str) -> Result<AccountRecord> {
        if !is_handle(handle) {
            return Err(no_such_account());
        }
        repository::find_account_by_handle(&self.0.db, handle).await?.ok_or_else(no_such_account)
    }

    pub async fn require_account(&self, id: &str) -> Result<AccountRecord> {
        repository::find_account(&self.0.db, id).await?.ok_or_else(no_such_account)
    }

    pub async fn update_profile(&self, account_id: &str, patch: ProfilePatch) -> Result<AccountRecord> {
        self.require_account(account_id).await?;
        repository::update_profile(&self.0.db, account_id, patch, self.0.now()).await?;
        self.require_account(account_id).await
    }

    pub async fn change_handle(&self, account_id: &str, next: &str) -> Result<AccountRecord> {
        let account = self.require_account(account_id).await?;
        if account.handle == next {
            return Ok(account);
        }
        let now = self.0.now();
        if let Some(last) = account.handle_changed_at {
            let elapsed = now.days_since(last);
            if elapsed < COOLDOWN_DAYS as f64 {
                let message = format!(
                    "This handle was changed {} days ago and can be changed again in {} days.",
                    elapsed.floor(),
                    (COOLDOWN_DAYS as f64 - elapsed).ceil()
                );
                let details = json!({ "changed_at": last, "available_at": last.plus_days(COOLDOWN_DAYS) });
                return Err(Error::conflict("handle_cooldown", message).with(details));
            }
        }
        self.assert_handle_available(next).await?;
        let tx = self.0.db.begin().await?;
        repository::replace_handle(&tx, &ulid(), account_id, &account.handle, next, now)
            .await
            .map_err(|error| lost_handle(error, next))?;
        tx.commit().await?;
        self.require_account(account_id).await
    }

    pub async fn list_emails(&self, account_id: &str) -> Result<Vec<EmailRecord>> {
        Ok(repository::list_emails(&self.0.db, account_id).await?)
    }

    /// Adds an address. The first of an account is its primary one, a later one is not.
    pub async fn add_email(&self, account_id: &str, email: &str) -> Result<EmailRecord> {
        let db = &self.0.db;
        self.require_account(account_id).await?;
        if repository::email_exists(db, email).await? {
            return Err(email_taken());
        }
        let (id, own) = (ulid(), repository::list_emails(db, account_id).await?.len());
        if own >= MAX_EMAILS {
            let message = format!("An account has at most {MAX_EMAILS} addresses.");
            return Err(Error::conflict("too_many_emails", message));
        }
        repository::insert_email(db, &id, account_id, email, own == 0, self.0.now()).await.map_err(lost_email)?;
        repository::find_email(db, &id).await?.ok_or_else(no_such_email)
    }

    pub async fn make_primary(&self, account_id: &str, email_id: &str) -> Result<()> {
        let email = self.email_of(account_id, email_id).await?;
        if email.verified_at.is_none() {
            // Otherwise whoever can add an address could redirect password resets to it.
            return Err(Error::bad_request(
                "email_not_verified",
                "Verify this address before making it the primary one.",
            ));
        }
        let tx = self.0.db.begin().await?;
        repository::set_primary_email(&tx, account_id, email_id, self.0.now()).await?;
        Ok(tx.commit().await?)
    }

    pub async fn remove_email(&self, account_id: &str, email_id: &str) -> Result<()> {
        if self.email_of(account_id, email_id).await?.is_primary {
            return Err(email_is_primary());
        }
        // None are deleted when it became the primary one in the meantime.
        let deleted = repository::delete_email(&self.0.db, email_id).await?;
        if deleted > 0 { Ok(()) } else { Err(email_is_primary()) }
    }

    pub async fn list_members(&self, org_id: &str) -> Result<Vec<MemberRecord>> {
        Ok(repository::list_members(&self.0.db, org_id).await?)
    }

    /// Every organization a user belongs to, oldest membership first.
    pub async fn list_orgs_of(&self, user_id: &str) -> Result<Vec<MemberRecord>> {
        Ok(repository::list_orgs_of(&self.0.db, user_id).await?)
    }

    pub async fn add_member(&self, org_id: &str, user_id: &str, role: OrgRole, invited_by: &str) -> Result<()> {
        if self.require_account(org_id).await?.kind != AccountKind::Org {
            return Err(Error::bad_request("not_an_org", "That account is a user, not an organization."));
        }
        if self.require_account(user_id).await?.kind != AccountKind::User {
            return Err(Error::bad_request("not_a_user", "Only a user can be a member of an organization."));
        }
        if role == OrgRole::Owner {
            return Err(Error::bad_request(
                "cannot_invite_owner",
                "An organization has exactly one owner. Use ownership transfer instead.",
            ));
        }
        if repository::find_membership(&self.0.db, org_id, user_id).await?.is_some() {
            return Err(Error::conflict("already_a_member", "That user is already a member."));
        }
        Ok(repository::insert_member(&self.0.db, org_id, user_id, role, Some(invited_by), self.0.now()).await?)
    }

    pub async fn change_role(&self, org_id: &str, user_id: &str, role: OrgRole) -> Result<()> {
        if self.member(org_id, user_id).await?.role == OrgRole::Owner {
            return Err(Error::bad_request(
                "cannot_demote_owner",
                "Transfer ownership before changing the owner\u{2019}s role.",
            ));
        }
        if role == OrgRole::Owner {
            return Err(Error::bad_request(
                "cannot_promote_to_owner",
                "An organization has exactly one owner. Use ownership transfer instead.",
            ));
        }
        member_found(repository::set_role(&self.0.db, org_id, user_id, role, self.0.now()).await?)
    }

    pub async fn remove_member(&self, org_id: &str, user_id: &str) -> Result<()> {
        if self.member(org_id, user_id).await?.role == OrgRole::Owner {
            // Without an owner nobody could delete or transfer the organization.
            return Err(Error::bad_request("cannot_remove_owner", "Transfer ownership before removing the owner."));
        }
        member_found(repository::delete_member(&self.0.db, org_id, user_id).await?)
    }

    pub async fn transfer_ownership(&self, org_id: &str, from_user_id: &str, to_user_id: &str) -> Result<()> {
        let db = &self.0.db;
        let from = repository::find_membership(db, org_id, from_user_id).await?;
        if from.is_none_or(|member| member.role != OrgRole::Owner) {
            return Err(not_the_owner());
        }
        if repository::find_membership(db, org_id, to_user_id).await?.is_none() {
            return Err(Error::bad_request("not_a_member", "Ownership can only be transferred to an existing member."));
        }
        if from_user_id == to_user_id {
            return Ok(());
        }
        // Demotes first: a unique index allows one owner.
        let (tx, at) = (db.begin().await?, self.0.now());
        assert_may_own_another(&tx, to_user_id, at).await?;
        if repository::demote_owner(&tx, org_id, from_user_id, at).await? == 0 {
            return Err(not_the_owner());
        }
        member_found(repository::set_role(&tx, org_id, to_user_id, OrgRole::Owner, at).await?)?;
        Ok(tx.commit().await?)
    }

    /// Answers the role a caller holds in an organization, which must be at least this one.
    pub async fn require_role(&self, org_id: &str, caller_id: &str, at_least: OrgRole) -> Result<OrgRole> {
        // A token owned by an organization acts as the organization, which has no
        // membership in itself. A user account gets no such answer: it falls through to
        // the lookup, so that nobody passes this check with a handle of their own.
        if org_id == caller_id {
            let account = repository::find_account(&self.0.db, org_id).await?;
            if account.is_some_and(|account| account.kind == AccountKind::Org) {
                return Ok(OrgRole::Owner);
            }
        }
        let membership = repository::find_membership(&self.0.db, org_id, caller_id).await?;
        // 404 rather than 403: a stranger should not learn that the organization exists.
        let held = membership.ok_or_else(|| Error::not_found("account_not_found", "No such organization."))?.role;
        if held < at_least {
            let message = format!("This action needs the {} role or higher.", at_least.name());
            let details = json!({ "held": held.name(), "required": at_least.name() });
            return Err(Error::forbidden("insufficient_role", message).with(details));
        }
        Ok(held)
    }

    /// Refuses a caller that may not act for an account: a user account is its own, and
    /// an organization belongs to whoever holds the role. A user account of somebody else
    /// is 404, because a 403 would confirm that it exists.
    pub async fn assert_may_administer(&self, account: &AccountRecord, caller_id: &str, role: OrgRole) -> Result<()> {
        match account.kind {
            AccountKind::User if account.id == caller_id => Ok(()),
            AccountKind::User => Err(no_such_account()),
            AccountKind::Org => self.require_role(&account.id, caller_id, role).await.map(drop),
        }
    }

    pub async fn org_settings(&self, org_id: &str) -> Result<OrgSettingsRecord> {
        repository::find_org_settings(&self.0.db, org_id)
            .await?
            .ok_or_else(|| Error::not_found("org_settings_missing", "That organization has no settings row."))
    }

    /// Names the reason before the database refuses the handle without one.
    async fn assert_handle_available(&self, handle: &str) -> Result<()> {
        if is_reserved_handle(handle) {
            return Err(Error::conflict("handle_reserved", format!("The handle \"{handle}\" is reserved.")));
        }
        if repository::find_account_by_handle(&self.0.db, handle).await?.is_some() {
            return Err(handle_taken(handle));
        }
        Ok(())
    }

    async fn email_of(&self, account_id: &str, email_id: &str) -> Result<EmailRecord> {
        let email = repository::find_email(&self.0.db, email_id).await?;
        email.filter(|email| email.account_id == account_id).ok_or_else(no_such_email)
    }

    async fn member(&self, org_id: &str, user_id: &str) -> Result<MemberRecord> {
        repository::find_membership(&self.0.db, org_id, user_id)
            .await?
            .ok_or_else(|| Error::not_found("not_a_member", "That user is not a member."))
    }
}
