//! Small pieces every central router shares.
//!
//! The plugins are Java clients built on Gson. It writes a `long` as a string where
//! precision matters and an `int` as a number, and it keeps explicit nulls: a field that is
//! null means "clear it", and a field that is absent means "leave it".

use std::sync::LazyLock;

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::http::{Params, Validated};

/// A UUID as Java writes it, in either case.
static UUID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$").expect("a pattern")
});

/// The most characters of items in Base64, which fit the 16 MB of a MySQL `mediumtext`.
pub const MAX_CONTENTS: usize = 16_000_000;

/// `player`, `clan`, `guild`, or any type another plugin defines, in snake case, as long
/// as the plugins store it.
static ACCOUNT_TYPE: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[a-z][a-z0-9_]{0,49}$").expect("a pattern"));

/// A UUID in a body or a query string, in lower case.
pub fn uuid(field: Validated<'_, String>) -> Validated<'_, String> {
    field.matches(&UUID, "Not a UUID.").lower()
}

/// An account type in a body or a query string.
pub fn account_type(field: Validated<'_, String>) -> Validated<'_, String> {
    field.matches(&ACCOUNT_TYPE, "Not an account type.")
}

/// A UUID in a path, in lower case.
pub fn uuid_param(name: &str, value: &str) -> Result<String, Error> {
    if UUID.is_match(value) {
        return Ok(value.to_lowercase());
    }
    Err(Error::bad_request("invalid_uuid", format!("{name} is not a UUID.")))
}

/// A whole number that is not negative, in a path.
pub fn int_param(name: &str, value: &str) -> Result<i64, Error> {
    let is_short_number = (1..=9).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_digit());
    let number = if is_short_number { value.parse().ok() } else { None };
    number.ok_or_else(|| Error::bad_request("invalid_number", format!("{name} is not a number.")))
}

/// An account as the central families key it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountKey {
    pub account_type: String,
    pub account_uuid: String,
}

impl AccountKey {
    /// Reads the `{accountType}/{accountUuid}` pair of a path.
    pub fn from_path(account_type: &str, account_uuid: &str) -> Result<Self, Error> {
        if !ACCOUNT_TYPE.is_match(account_type) {
            return Err(Error::bad_request("invalid_account_type", "accountType is not an account type."));
        }
        Ok(Self { account_type: account_type.to_owned(), account_uuid: uuid_param("accountUuid", account_uuid)? })
    }
}

/// For a route whose only parameters are `{accountType}/{accountUuid}`. A route with more
/// of them takes `Params<(String, String, ...)>` and calls `AccountKey::from_path`.
impl<S: Send + Sync> FromRequestParts<S> for AccountKey {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Error> {
        let Params((account_type, account_uuid)) = Params::<(String, String)>::from_request_parts(parts, state).await?;
        Self::from_path(&account_type, &account_uuid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAYER: &str = "11111111-2222-3333-4444-ABCDEFABCDEF";

    #[test]
    fn reads_path_parameters() {
        assert_eq!(uuid_param("id", PLAYER).unwrap(), PLAYER.to_lowercase());
        assert_eq!(uuid_param("id", "x").unwrap_err().code(), Some("invalid_uuid"));
        assert_eq!(int_param("page", "012").unwrap(), 12);
        for wrong in ["", "-1", "1.5", "1234567890"] {
            assert_eq!(int_param("page", wrong).unwrap_err().code(), Some("invalid_number"));
        }
    }

    #[test]
    fn an_account_type_has_at_most_50_characters() {
        assert!(AccountKey::from_path(&"a".repeat(50), PLAYER).is_ok());
        for wrong in ["", "Player", "1a", &"a".repeat(51)] {
            let error = AccountKey::from_path(wrong, PLAYER).unwrap_err();
            assert_eq!(error.code(), Some("invalid_account_type"));
        }
    }
}
