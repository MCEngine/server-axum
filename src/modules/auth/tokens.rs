//! API tokens, refresh tokens and access tokens.

use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::util::digest::sha256_hex;
use crate::util::ids::secret_token;

const API_TOKEN_PREFIX: &str = "mcpm_";
const PREFIX_LENGTH: usize = 8;
const ISSUER: &str = "mcpluginmanager";
const AUDIENCE: &str = "mcpluginmanager-api";

/// What an API token may do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    ArtifactRead,
    ArtifactWrite,
    ProductWrite,
    FleetRead,
    FleetWrite,
}

impl Scope {
    pub const ALL: [Self; 5] =
        [Self::ArtifactRead, Self::ArtifactWrite, Self::ProductWrite, Self::FleetRead, Self::FleetWrite];

    /// The names, in the order validation messages list them.
    pub const NAMES: &'static [&'static str] =
        &["artifact:read", "artifact:write", "product:write", "fleet:read", "fleet:write"];

    pub fn name(self) -> &'static str {
        match self {
            Self::ArtifactRead => "artifact:read",
            Self::ArtifactWrite => "artifact:write",
            Self::ProductWrite => "product:write",
            Self::FleetRead => "fleet:read",
            Self::FleetWrite => "fleet:write",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|scope| scope.name() == name)
    }
}

/// A new API token. The token is shown once, only its hash is stored.
pub struct MintedApiToken {
    pub token: String,
    pub prefix: String,
    pub hash: String,
}

/// `mcpm_`, eight characters to look the token up by, and the secret. The first part
/// tells it from an access token, which never starts with it.
pub fn mint_api_token() -> MintedApiToken {
    let prefix = secret_token()[..PREFIX_LENGTH].to_owned();
    let token = format!("{API_TOKEN_PREFIX}{prefix}{}", secret_token());
    MintedApiToken { hash: sha256_hex(&token), token, prefix }
}

/// The lookup prefix and the hash of a presented API token, or nothing when it is none.
pub fn parse_api_token(presented: &str) -> Option<(&str, String)> {
    let body = presented.strip_prefix(API_TOKEN_PREFIX)?;
    if body.len() < PREFIX_LENGTH + 16 {
        return None;
    }
    Some((body.get(..PREFIX_LENGTH)?, sha256_hex(presented)))
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AccessClaims {
    /// The session.
    pub sid: String,
    /// The account.
    pub sub: String,
    iat: u64,
    exp: u64,
    iss: String,
    aud: String,
}

/// Signs a short-lived access token. Its times come from the system clock, because the
/// library that verifies it reads that one.
pub fn sign_access_token(secret: &str, account_id: &str, session_id: &str, ttl_seconds: i64) -> Result<String> {
    let now = jsonwebtoken::get_current_timestamp();
    let claims = AccessClaims {
        sid: session_id.to_owned(),
        sub: account_id.to_owned(),
        iat: now,
        exp: now + ttl_seconds.unsigned_abs(),
        iss: ISSUER.to_owned(),
        aud: AUDIENCE.to_owned(),
    };
    let key = EncodingKey::from_secret(secret.as_bytes()).map_err(Error::internal)?;
    encode(&Header::new(Algorithm::HS256), &claims, &key).map_err(Error::internal)
}

/// The claims of an access token, or nothing for any reason it is not valid. The
/// algorithm is pinned: a header that names another one is refused.
pub fn verify_access_token(secret: &str, token: &str) -> Option<AccessClaims> {
    let mut rules = Validation::new(Algorithm::HS256);
    rules.leeway = 0;
    rules.set_issuer(&[ISSUER]);
    rules.set_audience(&[AUDIENCE]);
    let key = DecodingKey::from_secret(secret.as_bytes()).ok()?;
    decode(token, &key, &rules).ok().map(|token| token.claims)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    /// Signed by the TypeScript server with this secret, valid until 2126.
    const FROM_NODE: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzaWQiOiJzZXNzaW9uIiwic3ViIjoiYWNjb3VudCIsImlhdCI6MTc5ODA5MzUwOCwiZXhwIjo0OTUxNjkzNTA4LCJpc3MiOiJtY3BsdWdpbm1hbmFnZXIiLCJhdWQiOiJtY3BsdWdpbm1hbmFnZXItYXBpIn0.brAnqz4ImIDibemnOBMWzmT2ZDnBSHnf7eXazpFhr10";

    #[test]
    fn an_api_token_is_found_by_its_prefix() {
        let minted = mint_api_token();
        assert_eq!(minted.token.len(), 5 + 8 + 43);
        assert_eq!(parse_api_token(&minted.token), Some((minted.prefix.as_str(), minted.hash)));
        assert_eq!(parse_api_token("mcpm_short"), None);
        assert_eq!(parse_api_token("eyJhbGciOiJIUzI1NiJ9"), None);
    }

    #[test]
    fn an_access_token_reads_back_and_node_tokens_do() {
        let token = sign_access_token(SECRET, "account", "session", 60).unwrap();
        let claims = verify_access_token(SECRET, &token).unwrap();
        assert_eq!((claims.sub.as_str(), claims.sid.as_str()), ("account", "session"));
        assert!(
            token.starts_with("eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.")
                || token.starts_with("eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.")
        );
        let claims = verify_access_token(SECRET, FROM_NODE).unwrap();
        assert_eq!((claims.sub.as_str(), claims.sid.as_str()), ("account", "session"));
    }

    #[test]
    fn refuses_another_secret_an_ended_token_and_another_algorithm() {
        let token = sign_access_token(SECRET, "account", "session", 60).unwrap();
        assert!(verify_access_token(&"b".repeat(32), &token).is_none());
        let unsigned = format!("eyJhbGciOiJub25lIn0.{}.", token.split('.').nth(1).unwrap());
        assert!(verify_access_token(SECRET, &unsigned).is_none());
        let ended = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiJhIn0.x";
        assert!(verify_access_token(SECRET, ended).is_none());
        assert!(verify_access_token(SECRET, "x").is_none());
    }
}
