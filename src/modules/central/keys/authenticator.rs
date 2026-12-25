//! Turns the credential of a request into a caller, or into nothing.

use axum::extract::FromRef;

use super::replay_guard::ReplayGuard;
use super::repository::ActiveApiKey;
use super::scopes::EVERY_SCOPE;
use super::service::ApiKeyService;
use super::signature::{SignedClaim, SignedRequest, parse_signature_header};
use crate::error::{Error, Result};
use crate::state::AppState;
use crate::util::clock::Timestamp;
use crate::util::digest::{constant_time_eq, sha256_hex};

/// Who sent a central request, and which families it may call. A handler takes it as
/// `Extension<CentralCaller>`.
#[derive(Clone, Debug)]
pub struct CentralCaller {
    /// `master` for the master key of the deployment, else the id of the key.
    pub id: String,
    pub scopes: Vec<String>,
}

/// What a signature covers of a request, beside its time and nonce.
pub struct PresentedRequest<'a> {
    pub method: &'a str,
    /// The path and query exactly as received.
    pub path: &'a str,
    pub body_sha256: &'a str,
}

/// A key in force that a request names, with a signature nobody checked yet.
pub struct ClaimedKey {
    key: ActiveApiKey,
    claim: SignedClaim,
}

impl ClaimedKey {
    pub fn id(&self) -> &str {
        &self.key.record.id
    }
}

/// Accepts two credentials:
///
/// - The signature of an issued key over the request, with the scopes of that key. The
///   private key never leaves the game server, and a captured request cannot be replayed.
/// - `Bearer <MCCENTRAL_SERVER_API_KEY>`, the master key, with every scope, when the
///   deployment has one. It is compared on hashes, so the comparison takes the same time
///   for any guess.
pub struct CentralAuthenticator {
    master_hash: Option<String>,
    replay: ReplayGuard,
}

impl CentralAuthenticator {
    pub fn new(master_key: Option<&str>, window_ms: i64, start: Timestamp) -> Self {
        Self { master_hash: master_key.map(sha256_hex), replay: ReplayGuard::new(window_ms, start) }
    }

    pub fn by_master_key(&self, authorization: &str) -> Option<CentralCaller> {
        let (secret, expected) = (bearer(authorization)?, self.master_hash.as_ref()?);
        constant_time_eq(sha256_hex(secret), expected)
            .then(|| CentralCaller { id: "master".to_owned(), scopes: vec![EVERY_SCOPE.to_owned()] })
    }

    /// Everything the header alone can prove. A request signed before this server started
    /// is asked to come again with a new signature: its nonce may have been used before the
    /// start, which nothing remembers.
    pub async fn claimed_key(&self, app: &AppState, authorization: &str) -> Result<Option<ClaimedKey>> {
        let Some(claim) = parse_signature_header(authorization) else { return Ok(None) };
        if !self.replay.is_fresh(claim.timestamp, app.now()) {
            return Ok(None);
        }
        let Some(key) = ApiKeyService::from_ref(app).active(&claim.key_id).await? else { return Ok(None) };
        self.replay.after_start(claim.timestamp).map_err(Error::too_many_requests)?;
        Ok(Some(ClaimedKey { key, claim }))
    }

    pub async fn by_signature(
        &self,
        app: &AppState,
        ClaimedKey { key, claim }: ClaimedKey,
        request: PresentedRequest<'_>,
    ) -> Result<Option<CentralCaller>> {
        let signed = SignedRequest {
            method: request.method,
            path: request.path,
            timestamp: claim.timestamp,
            nonce: &claim.nonce,
            body_sha256: request.body_sha256,
        };
        // The nonce comes after the signature, or an unsigned request could burn the one of
        // another caller.
        if !signed.is_signed_by(&key.public_key, &claim.signature)
            || !self.replay.admit(&key.record.id, &claim.nonce, claim.timestamp, app.now())
        {
            return Ok(None);
        }
        ApiKeyService::from_ref(app).mark_used(&key.record).await?;
        Ok(Some(CentralCaller { id: key.record.id, scopes: key.record.scopes }))
    }
}

/// The secret after `Bearer`, in any case.
fn bearer(header: &str) -> Option<&str> {
    let (scheme, secret) = header.split_once(char::is_whitespace)?;
    (scheme.eq_ignore_ascii_case("bearer") && !secret.trim().is_empty()).then(|| secret.trim())
}
