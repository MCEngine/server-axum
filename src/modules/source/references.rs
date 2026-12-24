//! Turning a reference to an artifact into the address it is fetched from.

use std::sync::LazyLock;

use regex::Regex;

use crate::error::{Error, Result};

pub const SOURCE_TYPES: &[&str] = &["spigotmc", "modrinth", "hangar", "github_release", "direct_url"];

#[derive(Debug, PartialEq, Eq)]
pub struct Location {
    pub url: String,
    pub file_name: String,
}

/// The address of a reference. Each kind has a shape that is checked before it goes into
/// an address, so a `..` or a `/` in it cannot lead to another part of that host. A direct
/// address is not judged here: `util::net` does that for every address.
pub fn locate(source_type: &str, reference: &str) -> Result<Location> {
    match source_type {
        "spigotmc" => spigotmc(reference),
        "modrinth" => modrinth(reference),
        "hangar" => hangar(reference),
        "github_release" => github_release(reference),
        _ => Ok(direct_url(reference)),
    }
}

fn invalid(message: &str) -> Error {
    Error::bad_request("invalid_source_ref", message)
}

fn is_slug(text: &str) -> bool {
    static SLUG: LazyLock<Regex> =
        LazyLock::new(|| Regex::new("^[A-Za-z0-9](?:[A-Za-z0-9._-]{0,62}[A-Za-z0-9])?$").expect("a valid pattern"));
    SLUG.is_match(text)
}

fn spigotmc(id: &str) -> Result<Location> {
    if !(1..=12).contains(&id.len()) || !id.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(invalid("A SpigotMC reference is a numeric resource id."));
    }
    Ok(Location {
        url: format!("https://api.spiget.org/v2/resources/{id}/download"),
        file_name: format!("spigot-{id}.jar"),
    })
}

fn modrinth(slug: &str) -> Result<Location> {
    if !is_slug(slug) {
        return Err(invalid("A Modrinth reference is a project slug or id."));
    }
    Ok(Location {
        url: format!("https://api.modrinth.com/v2/project/{slug}/version"),
        file_name: format!("{slug}.jar"),
    })
}

fn hangar(reference: &str) -> Result<Location> {
    let mut parts = reference.split('/');
    match (parts.next(), parts.next()) {
        (Some(owner), Some(slug)) if is_slug(owner) && is_slug(slug) => Ok(Location {
            url: format!("https://hangar.papermc.io/api/v1/projects/{owner}/{slug}/latestrelease"),
            file_name: format!("{slug}.jar"),
        }),
        _ => Err(invalid("A Hangar reference is owner/slug.")),
    }
}

fn github_release(reference: &str) -> Result<Location> {
    static REFERENCE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new("^([A-Za-z0-9][A-Za-z0-9._-]{0,38})/([A-Za-z0-9._-]{1,100})@([A-Za-z0-9._-]{1,100})$")
            .expect("a valid pattern")
    });
    let parts = REFERENCE.captures(reference).map(|captures| captures.extract::<3>().1);
    match parts {
        // The pattern lets these through, and an address reads them as directories.
        Some([owner, repo, tag]) if ![repo, tag].iter().any(|part| [".", ".."].contains(part)) => Ok(Location {
            url: format!("https://api.github.com/repos/{owner}/{repo}/releases/tags/{tag}"),
            file_name: format!("{repo}-{tag}.jar"),
        }),
        _ => Err(invalid("A GitHub reference is owner/repo@tag.")),
    }
}

fn direct_url(url: &str) -> Location {
    let path = url.split('?').next().unwrap_or_default();
    let name = path.rsplit('/').next().filter(|name| name.ends_with(".jar"));
    Location { url: url.to_owned(), file_name: name.unwrap_or("artifact.jar").to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_an_address_and_a_name_for_each_kind() {
        for (source_type, reference, url, file_name) in [
            ("spigotmc", "12345", "https://api.spiget.org/v2/resources/12345/download", "spigot-12345.jar"),
            ("modrinth", "worldedit", "https://api.modrinth.com/v2/project/worldedit/version", "worldedit.jar"),
            (
                "hangar",
                "EssentialsX/Essentials",
                "https://hangar.papermc.io/api/v1/projects/EssentialsX/Essentials/latestrelease",
                "Essentials.jar",
            ),
            (
                "github_release",
                "acme/tools@v1.2.3",
                "https://api.github.com/repos/acme/tools/releases/tags/v1.2.3",
                "tools-v1.2.3.jar",
            ),
            ("direct_url", "https://example.com/a.jar?x=/b", "https://example.com/a.jar?x=/b", "a.jar"),
            // Named after the reference, and never after what the source says.
            ("direct_url", "https://example.com/evil.sh", "https://example.com/evil.sh", "artifact.jar"),
        ] {
            let location = Location { url: url.to_owned(), file_name: file_name.to_owned() };
            assert_eq!(locate(source_type, reference).unwrap(), location);
        }
    }

    #[test]
    fn refuses_a_reference_that_would_lead_elsewhere() {
        for (source_type, reference) in [
            ("spigotmc", "../../admin"),
            ("spigotmc", ""),
            ("spigotmc", "1234567890123"),
            ("spigotmc", "\u{0661}"),
            ("modrinth", "../../../etc/passwd"),
            ("hangar", "owner/../../x"),
            ("hangar", "owner"),
            ("github_release", "a/b@../../c"),
            ("github_release", "a/b@.."),
            ("github_release", "a/..@x"),
        ] {
            let error = locate(source_type, reference).unwrap_err();
            assert_eq!(error.code(), Some("invalid_source_ref"), "{source_type} {reference}");
        }
    }
}
