//! What others see of an account.

use serde_json::{Value, json};

use super::repository::AccountRecord;

/// An account as anybody sees it: no email, no status. An empty field is left out, so an
/// absent key means absent.
pub fn public_account(account: &AccountRecord) -> Value {
    let mut view = json!({
        "id": account.id,
        "type": account.kind,
        "handle": account.handle,
        "display_name": account.display_name,
        "created_at": account.created_at,
    });
    if let Some(bio) = &account.bio {
        view["bio"] = json!(bio);
    }
    if let Some(avatar_url) = &account.avatar_url {
        view["avatar_url"] = json!(avatar_url);
    }
    view
}
