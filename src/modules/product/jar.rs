//! What an uploaded archive must be before it is stored.

use serde_json::json;

use crate::error::{Error, Result};
use crate::util::js;
use crate::util::zip::{ZipDirectory, has_zip_magic, is_unsafe_entry_name, read_central_directory};

// The shape of an archive has limits of its own: a file of 20 MB that declares 400 GB, or
// a million entries, is within any limit on its size.
const MAX_ENTRIES: usize = 20_000;
const MAX_UNCOMPRESSED_BYTES: u64 = 1_073_741_824;
const MAX_COMPRESSION_RATIO: f64 = 200.0;

/// The longest text from outside that is stored or shown, in UTF-16 code units.
const MAX_NAME: usize = 200;

/// The descriptors one of which makes an archive this kind of product.
fn descriptors_of(kind: &str) -> &'static [&'static str] {
    match kind {
        "bukkit_plugin" => &["plugin.yml", "paper-plugin.yml"],
        _ => &["fabric.mod.json", "META-INF/mods.toml", "META-INF/neoforge.mods.toml"],
    }
}

/// Refuses an archive that is not a jar of this kind, or that would harm whoever unpacks
/// it. Nothing is decompressed: finding out how large something becomes by unpacking it is
/// how a zip bomb wins.
pub fn inspect_jar(bytes: &[u8], kind: &str) -> Result<()> {
    if !has_zip_magic(bytes) {
        return Err(Error::unprocessable("not_a_jar", "That file is not a jar: it is not a zip archive."));
    }
    let directory = read_central_directory(bytes).map_err(|error| {
        Error::unprocessable("not_a_jar", format!("That file is not a valid zip archive: {}", error.0))
    })?;
    assert_safe_entries(&directory)?;
    assert_plausible_size(&directory, bytes.len())?;
    assert_kind(&directory, kind)
}

fn assert_safe_entries(directory: &ZipDirectory) -> Result<()> {
    for entry in &directory.entries {
        let message = if is_unsafe_entry_name(&entry.name) {
            "That archive contains an entry whose path would escape the directory it is extracted into."
        } else if entry.is_symlink {
            "That archive contains a symbolic link."
        } else {
            continue;
        };
        return Err(Error::unprocessable("unsafe_archive", message).with(json!({ "entry": shortened(&entry.name) })));
    }
    Ok(())
}

fn assert_plausible_size(directory: &ZipDirectory, archive_bytes: usize) -> Result<()> {
    let too_large = |message: String| Error::unprocessable("archive_too_large", message);
    if directory.entries.len() > MAX_ENTRIES {
        return Err(too_large(format!("That archive has more than {MAX_ENTRIES} entries.")));
    }
    let uncompressed = directory.total_uncompressed_size;
    if uncompressed > MAX_UNCOMPRESSED_BYTES {
        return Err(too_large("That archive declares more uncompressed data than is allowed.".into())
            .with(json!({ "uncompressed_bytes": uncompressed, "limit": MAX_UNCOMPRESSED_BYTES })));
    }
    let ratio = uncompressed as f64 / archive_bytes.max(1) as f64;
    if ratio > MAX_COMPRESSION_RATIO {
        return Err(too_large("That archive expands by more than is plausible for a jar.".into())
            .with(json!({ "ratio": ratio.round() as u64 })));
    }
    Ok(())
}

/// A mod published as a plugin would fail when somebody's server starts.
fn assert_kind(directory: &ZipDirectory, kind: &str) -> Result<()> {
    let expected = descriptors_of(kind);
    if directory.entries.iter().any(|entry| expected.contains(&entry.name.as_str())) {
        return Ok(());
    }
    let message = format!("A {} must contain one of: {}.", kind.replace('_', " "), expected.join(", "));
    Err(Error::unprocessable("wrong_artifact_kind", message).with(json!({ "expected": expected })))
}

/// Reduces the name of an uploaded file to one that is safe to store and to put into a
/// `Content-Disposition` header. It is never part of a path.
pub fn safe_file_name(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or_default();
    let clean: String = base.chars().filter(|c| !c.is_ascii_control() && *c != '"').collect();
    match shortened(js::trim(clean.trim_start_matches('.'))) {
        "" => "artifact.jar".to_owned(),
        name => name.to_owned(),
    }
}

fn shortened(text: &str) -> &str {
    let mut units = 0;
    let end = text.char_indices().find(|(_, c)| {
        units += c.len_utf16();
        units > MAX_NAME
    });
    end.map_or(text, |(at, _)| &text[..at])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_an_ordinary_name_and_reduces_a_path_to_its_last_part() {
        for (raw, safe) in [
            ("MyPlugin-1.0.0.jar", "MyPlugin-1.0.0.jar"),
            ("../../etc/passwd", "passwd"),
            ("C:\\Windows\\evil.jar", "evil.jar"),
            ("a\"b\\c.jar", "c.jar"),
            ("my\"quoted\".jar", "myquoted.jar"),
            ("a\r\nSet-Cookie: x=y.jar", "aSet-Cookie: x=y.jar"),
            ("", "artifact.jar"),
            ("...", "artifact.jar"),
            ("/", "artifact.jar"),
        ] {
            assert_eq!(safe_file_name(raw), safe);
        }
    }

    #[test]
    fn shortens_a_long_name_between_characters() {
        assert_eq!(safe_file_name(&"a".repeat(300)).len(), 200);
        // Two code units each, and the first character moves them off the even places.
        assert_eq!(shortened(&format!("a{}", "\u{1F600}".repeat(150))).chars().count(), 100);
    }
}
