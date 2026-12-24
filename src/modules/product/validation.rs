//! The rules for product ids, versions and what a version runs on.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Value, json};

use super::repository::Compatibility;
use crate::error::Result;
use crate::http::{Fields, Slot, Validated};
use crate::util::version::is_version_like;

pub const KINDS: &[&str] = &["bukkit_plugin", "mod_client", "mod_server"];
pub const VISIBILITIES: &[&str] = &["public", "unlisted", "private"];
const CHANNELS: &[&str] = &["release", "beta", "alpha"];
const PLATFORMS: &[&str] = &["spigot", "paper", "folia", "fabric", "forge", "neoforge"];
const RESERVED_SLUGS: &[&str] = &["new", "settings", "setting", "search", "api", "admin", "null", "undefined"];

pub fn is_reserved_slug(slug: &str) -> bool {
    RESERVED_SLUGS.contains(&slug)
}

/// A slug names a product in a URL, across every organization. Its shape is that of a
/// handle.
pub fn slug(field: Validated<'_, String>) -> Validated<'_, String> {
    static SLUG: LazyLock<Regex> =
        LazyLock::new(|| Regex::new("^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$").expect("a valid pattern"));
    field
        .min(2)
        .max(64)
        .matches(&SLUG, "A product id is lowercase letters, digits and hyphens, and cannot start or end with a hyphen.")
}

pub fn version(field: Validated<'_, String>) -> Validated<'_, String> {
    field
        .trim()
        .min(1)
        .max(64)
        .check(|version| is_version_like(version), "A version looks like 1.2.3, optionally with a -beta.1 suffix.")
}

pub fn channel(slot: Slot<'_>) -> Option<&'static str> {
    slot.choice(CHANNELS).optional()
}

/// The channel of a query. It is validated on its own, so its issues have no path.
pub fn channel_of_query(value: Option<Value>) -> Result<Option<&'static str>> {
    alone(value, channel)
}

/// The compatibility field of an upload, whose issues start at its items.
pub fn compatibility(value: Option<Value>) -> Result<Option<Vec<Compatibility>>> {
    alone(value, |slot| {
        let item = |fields: &mut Fields<'_>| Compatibility {
            platform: fields.choice("platform", PLATFORMS).required().to_owned(),
            minecraft_version: fields.text("minecraftVersion").trim().min(1).max(32).required(),
        };
        slot.list().each(|slot| slot.object(item).required()).optional()
    })
}

fn alone<T>(value: Option<Value>, read: impl FnOnce(Slot<'_>) -> T) -> Result<T> {
    let object = value.map_or_else(|| json!({}), |value| json!({ "": value }));
    let mut fields = Fields::new(Some(&object));
    let read = read(fields.field(""));
    fields.finish()?;
    Ok(read)
}
