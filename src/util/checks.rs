//! Formats of texts that arrive from outside.

use std::sync::LazyLock;

use regex::Regex;
use url::Url;

pub fn is_url(text: &str) -> bool {
    Url::parse(text).is_ok()
}

/// An address with a dotted domain. The local part has no leading, trailing or double dot.
pub fn is_email(text: &str) -> bool {
    static EMAIL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i-u)^([A-Z0-9_'+\-.]*)[A-Z0-9_+-]@([A-Z0-9][A-Z0-9\-]*\.)+[A-Z]{2,}$").expect("a valid pattern")
    });
    !text.starts_with('.') && !text.contains("..") && EMAIL.is_match(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_an_email_address() {
        for address in ["a@b.co", "first.last+tag@sub.example.com", "demo@mcengine.local", "o'x@e.org"] {
            assert!(is_email(address), "{address}");
        }
        for address in ["a@b", ".a@b.co", "a.@b.co", "a..b@c.co", "a b@c.co", "a@-b.co", "a@b.c1", ""] {
            assert!(!is_email(address), "{address}");
        }
    }

    #[test]
    fn recognises_a_url() {
        assert!(is_url("https://example.com/a"));
        assert!(!is_url("example.com/a"));
    }
}
