//! Hashing passwords with scrypt.
//!
//! A hash carries its own parameters, `scrypt$N$r$p$salt$hash`, so a higher cost can be
//! set later while old hashes still verify.

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use scrypt::Params;
use tokio::sync::Semaphore;
use unicode_normalization::UnicodeNormalization;

use crate::error::{Error, Result};
use crate::util::digest::constant_time_eq;

/// About 64 MB per hash, which is what makes a stolen table expensive to attack.
const LOG_N: u8 = 16;
const R: u32 = 8;
const P: u32 = 1;
const KEY_LENGTH: usize = 64;
/// No hash this server made needs more, so a stored one that asks for it is refused.
const MAX_MEMORY: u64 = 256 * 1024 * 1024;
const TURN_LIMIT_SECONDS: u64 = 10;

/// A well-formed hash that no password has. Checking against it when there is no account
/// takes as long as a real check, so the time does not say which addresses are registered.
pub const DECOY_HASH: &str = "scrypt$65536$8$1$AAAAAAAAAAAAAAAAAAAAAA$\
    AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

pub async fn hash_password(password: &str) -> Result<String> {
    let password = normalize(password);
    let salt = rand::random::<[u8; 16]>();
    let params = Params::new(LOG_N, R, P).map_err(Error::internal)?;
    let hash = derive(password, salt.to_vec(), params, KEY_LENGTH).await?;
    let encode = |bytes: &[u8]| URL_SAFE_NO_PAD.encode(bytes);
    Ok(format!("scrypt${}${R}${P}${}${}", 1u32 << LOG_N, encode(&salt), encode(&hash)))
}

/// Whether a password has this hash. A damaged hash has no password.
pub async fn verify_password(password: &str, stored: &str) -> Result<bool> {
    let Some(stored) = StoredHash::parse(stored) else { return Ok(false) };
    let derived = derive(normalize(password), stored.salt, stored.params, stored.hash.len()).await?;
    Ok(constant_time_eq(derived, stored.hash))
}

/// Whether a hash was made with a lower cost than new ones are.
pub fn needs_rehash(stored: &str) -> bool {
    StoredHash::parse(stored)
        .is_none_or(|stored| stored.params.log_n() < LOG_N || stored.params.r() < R || stored.params.p() < P)
}

struct StoredHash {
    params: Params,
    salt: Vec<u8>,
    hash: Vec<u8>,
}

impl StoredHash {
    fn parse(stored: &str) -> Option<Self> {
        let parts: Vec<&str> = stored.split('$').collect();
        let ["scrypt", n, r, p, salt, hash] = parts[..] else { return None };
        let (n, r, p): (u64, u32, u32) = (n.parse().ok()?, r.parse().ok()?, p.parse().ok()?);
        if !n.is_power_of_two() || n.checked_mul(128 * u64::from(r))? > MAX_MEMORY {
            return None;
        }
        let hash = URL_SAFE_NO_PAD.decode(hash).ok().filter(|hash| !hash.is_empty())?;
        let params = Params::new(u8::try_from(n.ilog2()).ok()?, r, p).ok()?;
        Some(Self { params, salt: URL_SAFE_NO_PAD.decode(salt).ok()?, hash })
    }
}

fn normalize(password: &str) -> String {
    password.nfkc().collect()
}

/// Runs scrypt on a thread that may block, since it takes a noticeable part of a second.
/// A few at a time, or a flood of logins would take all the memory. Who waits too long is
/// refused, or the queue would grow until nobody signs in.
async fn derive(password: String, salt: Vec<u8>, params: Params, length: usize) -> Result<Vec<u8>> {
    static TURNS: Semaphore = Semaphore::const_new(4);
    let turn = tokio::time::timeout(Duration::from_secs(TURN_LIMIT_SECONDS), TURNS.acquire()).await;
    let turn = turn.map_err(|_| Error::too_many_requests(TURN_LIMIT_SECONDS as i64))?.map_err(Error::internal)?;
    let work = move || {
        // Kept until the hash is done, also when the caller has gone.
        let _turn = turn;
        let mut key = vec![0; length];
        scrypt::scrypt(password.as_bytes(), &salt, &params, &mut key).map(|()| key)
    };
    tokio::task::spawn_blocking(work).await.map_err(Error::internal)?.map_err(Error::internal)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made by the TypeScript server for `pass\u{ff57}ord`, which normalizes to `password`.
    const FROM_NODE: &str = "scrypt$65536$8$1$cA0pDKJTUBMxpsrRovuy4Q$KH3w5DgdfUsFTqpL7RHViyhE883hNDtUcI5Q69QA4qhWFPNE_3m9JgocqH7zGGkfucrIJv6tnau_KzeCLp6jsg";

    #[tokio::test]
    async fn verifies_what_it_hashed_and_what_node_hashed() {
        let hash = hash_password("correct horse").await.unwrap();
        assert!(hash.starts_with("scrypt$65536$8$1$") && !needs_rehash(&hash));
        assert!(verify_password("correct horse", &hash).await.unwrap());
        assert!(!verify_password("wrong horse", &hash).await.unwrap());
        assert!(verify_password("password", FROM_NODE).await.unwrap());
        assert!(!verify_password("", DECOY_HASH).await.unwrap());
    }

    #[tokio::test]
    async fn refuses_a_damaged_hash_and_renews_a_cheap_one() {
        for damaged in ["", "x", "scrypt$65536$8$1$AAAA", "scrypt$3$8$1$AAAA$AAAA", "scrypt$1073741824$8$1$AAAA$AAAA"] {
            assert!(!verify_password("x", damaged).await.unwrap(), "{damaged}");
            assert!(needs_rehash(damaged));
        }
        assert!(needs_rehash("scrypt$16384$8$1$AAAA$AAAA"));
    }
}
