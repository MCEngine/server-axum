//! Identifiers and random secrets.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

use crate::util::clock::{Clock, SystemClock};

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ"; // Crockford base32
const TIME_LENGTH: usize = 10;
const RANDOM_LENGTH: usize = 16;

/// A ULID: 48 bits of millisecond timestamp then 80 bits of randomness, as 26
/// Crockford base32 characters.
///
/// Every identifier is one. It sorts by creation time, which keeps a primary key
/// index appending, and it carries no sequence, so nobody can enumerate rows by
/// counting.
pub fn ulid() -> String {
    ulid_at(u64::try_from(SystemClock.now().millis()).unwrap_or(0))
}

/// A ULID for a given moment. Only the low 48 bits of `millis` fit.
pub fn ulid_at(millis: u64) -> String {
    let time = (0..TIME_LENGTH).rev().map(|i| symbol((millis >> (5 * i)) as u8));
    let random = rand::random::<[u8; RANDOM_LENGTH]>().into_iter().map(symbol);
    time.chain(random).collect()
}

/// The symbol of the low five bits, which are uniform when the byte is.
fn symbol(byte: u8) -> char {
    ALPHABET[usize::from(byte & 0x1f)] as char
}

pub fn is_ulid(value: &str) -> bool {
    value.len() == TIME_LENGTH + RANDOM_LENGTH && value.bytes().all(|b| ALPHABET.contains(&b))
}

/// A URL-safe secret of 32 random bytes, for an API token or a refresh token.
pub fn secret_token() -> String {
    URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn a_ulid_is_26_crockford_characters_that_sort_by_time() {
        assert!(is_ulid(&ulid()));
        assert!(ulid_at(1_000_000_000_000) < ulid_at(2_000_000_000_000));
        assert!(ulid_at(1_469_918_176_385).starts_with("01ARYZ6S41"));
        assert_eq!((0..1000).map(|_| ulid_at(1)).collect::<HashSet<_>>().len(), 1000);
    }

    #[test]
    fn refuses_what_is_no_ulid() {
        assert!(!is_ulid("01ARYZ6S41"));
        assert!(!is_ulid("01ARYZ6S41TSV4RRFFQ69G5FAU")); // U is not in the alphabet
    }

    #[test]
    fn a_secret_is_url_safe() {
        let token = secret_token();
        assert_eq!(token.len(), 43);
        assert!(token.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
        assert_ne!(token, secret_token());
    }
}
