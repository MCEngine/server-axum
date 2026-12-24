//! Turns the credential of a request into a caller, or into nothing.

use axum::extract::FromRef;

use super::replay_guard::ReplayGuard;
use super::scopes::EVERY_SCOPE;
use super::service::ApiKeyService;
use super::signature::{SignedRequest, parse_signature_header};
use crate::error::Result;
use crate::state::AppState;
use crate::util::digest::{constant_time_eq, sha256_hex};

/// Who sent a central request, and which families it may call.
#[derive(Clone, Debug)]
pub struct CentralCaller {
    /// `master` for the master key of the deployment, else the id of the key.
    pub id: String,
    pub scopes: Vec<String>,
}

/// What authentication reads of a request.
pub struct PresentedRequest<'a> {
    pub authorization: Option<&'a str>,
    pub method: &'a str,
    /// The path and query exactly as received.
    pub path: &'a str,
    pub body_sha256: &'a str,
}

/// Accepts two credentials:
///
/// - `Bearer <MCCENTRAL_SERVER_API_KEY>`, the master key, with every scope. It is compared
///   on hashes, so the comparison takes the same time for any guess.
/// - The signature of an issued key over the request, with the scopes of that key. The
///   private key never leaves the game server, and a captured request cannot be replayed.
pub struct CentralAuthenticator {
    master_hash: Option<String>,
    replay: ReplayGuard,
}

impl CentralAuthenticator {
    pub fn new(master_key: Option<&str>, window_ms: i64) -> Self {
        Self { master_hash: master_key.map(sha256_hex), replay: ReplayGuard::new(window_ms) }
    }

    pub async fn authenticate(&self, app: &AppState, request: PresentedRequest<'_>) -> Result<Option<CentralCaller>> {
        let Some(authorization) = request.authorization else { return Ok(None) };
        match bearer(authorization) {
            Some(secret) => Ok(self.by_master_key(secret)),
            None => self.by_signature(app, authorization, &request).await,
        }
    }

    fn by_master_key(&self, secret: &str) -> Option<CentralCaller> {
        let expected = self.master_hash.as_ref()?;
        constant_time_eq(sha256_hex(secret), expected)
            .then(|| CentralCaller { id: "master".to_owned(), scopes: vec![EVERY_SCOPE.to_owned()] })
    }

    async fn by_signature(
        &self,
        app: &AppState,
        header: &str,
        request: &PresentedRequest<'_>,
    ) -> Result<Option<CentralCaller>> {
        let keys = ApiKeyService::from_ref(app);
        let Some(claim) = parse_signature_header(header) else { return Ok(None) };
        let Some(key) = keys.active(&claim.key_id).await? else { return Ok(None) };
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
        keys.mark_used(&key.record).await?;
        Ok(Some(CentralCaller { id: key.record.id, scopes: key.record.scopes }))
    }
}

/// The secret after `Bearer`, in any case.
fn bearer(header: &str) -> Option<&str> {
    let (scheme, secret) = header.split_once(char::is_whitespace)?;
    (scheme.eq_ignore_ascii_case("bearer") && !secret.trim().is_empty()).then(|| secret.trim())
}
