//! What the MCIdentity plugins store: professions, players, and the skills, runes and
//! cosmetics of each player.
//!
//! A read answers 404 when there is nothing, which the client turns into its neutral
//! value. A write answers 204. Stats belong to identity keys;
//! the profession rows are keyed by whatever UUID the plugin sends, which is a key's.

mod cosmetics;
mod players;
mod professions;
mod slots;

use axum::Router;

use crate::error::Result;
use crate::http::{Fields, Validated};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .merge(professions::routes())
        .merge(players::routes())
        .merge(slots::routes())
        .merge(cosmetics::routes())
}

/// The code of a profession, a skill or a rune.
fn code(field: Validated<'_, String>) -> Validated<'_, String> {
    field.trim().min(1).max(64)
}

/// A code in a path, which fails like a field without a name.
fn code_param(value: &str) -> Result<String> {
    let value = serde_json::json!({ "": value });
    let mut fields = Fields::new(Some(&value));
    let code = code(fields.text("")).required();
    fields.finish()?;
    Ok(code)
}
