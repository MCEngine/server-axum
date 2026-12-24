//! Ordering of plugin versions.

use std::cmp::Ordering;
use std::sync::LazyLock;

use regex::Regex;

use crate::util::js;

const MAX_SEGMENTS: usize = 4;
const MAX_SEGMENT: u64 = 99_999;

/// The sortable form of a version, stored as `product_versions.version_norm`.
///
/// Compared as text, `1.9.0` sorts above `1.10.0`, so an update would run
/// backwards. Padding each segment makes a plain text comparison correct on every
/// database:
///
/// ```text
/// 1.10.0        -> 00001.00010.00000.00000|
/// 1.10.0-beta.1 -> 00001.00010.00000.00000|beta.1
/// ```
///
/// A release sorts below its own pre-release here, which is the wrong way round for
/// semver; [`compare_versions`] corrects that.
pub fn normalize_version(version: &str) -> String {
    let trimmed = js::trim(version);
    let trimmed = trimmed.strip_prefix(['v', 'V']).unwrap_or(trimmed);
    let (core, suffix) = trimmed.split_once('-').unwrap_or((trimmed, ""));
    let mut segments = core.split('.').map(leading_number);
    let padded: Vec<String> =
        (0..MAX_SEGMENTS).map(|_| format!("{:05}", segments.next().unwrap_or(0))).collect();
    format!("{}|{suffix}", padded.join("."))
}

/// The number a segment starts with, 0 when there is none, capped at five digits.
fn leading_number(segment: &str) -> u64 {
    let digits = segment.trim_start();
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
    match digits[..end].parse::<u64>() {
        Ok(number) => number.min(MAX_SEGMENT),
        Err(_) if end > 0 => MAX_SEGMENT,
        Err(_) => 0,
    }
}

/// Whether `version` looks like something this server can order.
pub fn is_version_like(version: &str) -> bool {
    static VERSION: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^v?[0-9]+(\.[0-9]+)*(-[0-9A-Za-z.-]+)?$").expect("a valid pattern"));
    VERSION.is_match(js::trim(version))
}

/// Orders two versions, a pre-release before its release as semver has it.
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let (a, b) = (normalize_version(a), normalize_version(b));
    let split = |text: &str| -> (String, String) {
        let (core, suffix) = text.split_once('|').unwrap_or((text, ""));
        (core.to_owned(), suffix.to_owned())
    };
    let ((core_a, suffix_a), (core_b, suffix_b)) = (split(&a), split(&b));
    core_a.cmp(&core_b).then_with(|| match (suffix_a.is_empty(), suffix_b.is_empty()) {
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        _ => suffix_a.cmp(&suffix_b),
    })
}

pub fn is_newer_than(candidate: &str, installed: &str) -> bool {
    compare_versions(candidate, installed).is_gt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pads_segments_so_a_text_sort_is_a_version_sort() {
        assert_eq!(normalize_version("1.10.0"), "00001.00010.00000.00000|");
        assert!(normalize_version("1.9.0") < normalize_version("1.10.0"));
        assert_eq!(normalize_version("2"), "00002.00000.00000.00000|");
        assert_eq!(normalize_version(" v3.2.1 "), normalize_version("3.2.1"));
        assert_eq!(normalize_version("1.0.0-beta.1"), "00001.00000.00000.00000|beta.1");
        assert_eq!(normalize_version("1.0-a-b"), "00001.00000.00000.00000|a-b");
        assert_eq!(normalize_version("1.x.3"), "00001.00000.00003.00000|");
        assert_eq!(normalize_version("1.2x.99999999999999999999999"), "00001.00002.99999.00000|");
    }

    #[test]
    fn sorts_a_list_the_way_a_person_would() {
        let mut list = ["1.10.0", "1.2.0", "0.9.9", "1.9.0", "2.0.0", "2.0.0-rc.1", "2.0.0-alpha"];
        list.sort_by(|a, b| compare_versions(a, b));
        assert_eq!(list, ["0.9.9", "1.2.0", "1.9.0", "1.10.0", "2.0.0-alpha", "2.0.0-rc.1", "2.0.0"]);
        assert!(is_newer_than("1.10.0", "1.9.0"));
        assert!(!is_newer_than("1.9.0", "1.9.0"));
    }

    #[test]
    fn recognises_a_version() {
        for version in ["1", "1.2", "1.2.3", "v1.2.3", "1.2.3-beta.1"] {
            assert!(is_version_like(version), "{version}");
        }
        for version in ["", "latest", "1.2.3 (build)", "../../etc/passwd"] {
            assert!(!is_version_like(version), "{version}");
        }
    }
}
