//! Items as the plugins write them.

use std::sync::LazyLock;

use regex::Regex;

use crate::http::Validated;
use crate::modules::central::http::MAX_CONTENTS;

static BASE64: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9+/=\r\n]+$").expect("a pattern"));

/// Items in Base64. Empty is never valid.
pub fn contents(field: Validated<'_, String>) -> Validated<'_, String> {
    field.min(1).max(MAX_CONTENTS).matches(&BASE64, "Not Base64.")
}
