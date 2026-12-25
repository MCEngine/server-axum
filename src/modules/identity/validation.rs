//! The rules for handles, names, addresses and roles.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::http::Validated;

/// Days a handle or a product slug is locked after it changes.
pub const COOLDOWN_DAYS: i64 = 30;

/// Names that would collide with a route or read as official.
const RESERVED: &[&str] = &[
    "about",
    "account",
    "accounts",
    "admin",
    "api",
    "assets",
    "auth",
    "blog",
    "dashboard",
    "docs",
    "download",
    "downloads",
    "explore",
    "fleet",
    "health",
    "help",
    "home",
    "login",
    "logout",
    "mcengine",
    "mcpluginmanager",
    "me",
    "new",
    "null",
    "org",
    "orgs",
    "product",
    "products",
    "register",
    "root",
    "search",
    "settings",
    "setting",
    "signin",
    "signup",
    "sources",
    "static",
    "status",
    "support",
    "system",
    "tokens",
    "undefined",
    "user",
    "users",
];

pub fn is_reserved_handle(handle: &str) -> bool {
    RESERVED.contains(&handle)
}

static HANDLE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$").expect("a valid pattern"));

/// A handle names a user or an organization, in one namespace. Lower case only, because
/// databases differ on whether a unique index tells `Alice` from `alice`.
pub fn handle(field: Validated<'_, String>) -> Validated<'_, String> {
    field
        .min(1)
        .max(39)
        .matches(&HANDLE, "A handle is lowercase letters, digits and hyphens, and cannot start or end with a hyphen.")
        .check(|handle| !handle.contains("--"), "A handle cannot contain two hyphens in a row.")
}

/// Whether a text can be a handle at all, for one in a path.
pub fn is_handle(text: &str) -> bool {
    text.len() <= 39 && HANDLE.is_match(text) && !text.contains("--")
}

pub fn display_name(field: Validated<'_, String>) -> Validated<'_, String> {
    field.trim().min(1).max(64)
}

pub fn email(field: Validated<'_, String>) -> Validated<'_, String> {
    field.trim().lower().email().max(254)
}

/// An address a page may link to. Another scheme, such as `javascript:`, would run there.
pub fn web_address(field: Validated<'_, String>) -> Validated<'_, String> {
    field.url().check(|url| url.starts_with("https://"), "Use an address that starts with https://")
}

/// What a member may do in an organization. The order is the order of privilege.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OrgRole {
    Member,
    Maintainer,
    Admin,
    Owner,
}

impl OrgRole {
    /// The names in the order validation messages list them.
    pub const NAMES: &'static [&'static str] = &["owner", "admin", "maintainer", "member"];

    pub fn name(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Admin => "admin",
            Self::Maintainer => "maintainer",
            Self::Member => "member",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        [Self::Owner, Self::Admin, Self::Maintainer, Self::Member].into_iter().find(|role| role.name() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_a_handle_from_what_is_none() {
        for good in ["a", "mc-engine", "0x"] {
            assert!(is_handle(good), "{good}");
        }
        for bad in ["", "Alice", "-a", "a-", "a--b", "a_b", &"a".repeat(40)] {
            assert!(!is_handle(bad), "{bad}");
        }
    }

    #[test]
    fn orders_roles_by_privilege() {
        assert!(OrgRole::Owner > OrgRole::Admin && OrgRole::Admin > OrgRole::Maintainer);
        assert!(OrgRole::Maintainer > OrgRole::Member);
    }
}
