//! Items as the plugins write them.

use std::sync::LazyLock;

use regex::Regex;

use crate::error::Result;
use crate::http::{JsonBody, Validated};

static BASE64: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9+/=\r\n]+$").expect("a pattern"));

/// Items in Base64. Empty is never valid.
pub fn contents(field: Validated<'_, String>) -> Validated<'_, String> {
    field.min(1).max(4_000_000).matches(&BASE64, "Not Base64.")
}

/// A body that holds only `contents`.
pub fn contents_body(body: &JsonBody) -> Result<String> {
    let mut fields = body.fields();
    let contents = contents(fields.text("contents")).required();
    fields.strict();
    fields.finish()?;
    Ok(contents)
}
