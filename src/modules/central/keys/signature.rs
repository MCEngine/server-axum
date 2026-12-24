//! The ML-DSA-65 signature of a request, as `Authorization: MCC-MLDSA65 key=...,ts=...,nonce=...,sig=...`.

use base64::Engine;
use base64::alphabet::URL_SAFE;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use fips204::ml_dsa_65::PublicKey;
use fips204::traits::{SerDes, Signer, Verifier};

use super::key_material::KeyMaterial;

pub const SIGNATURE_SCHEME: &str = "MCC-MLDSA65";

/// The first line of every signed message, naming the format so that it can change later.
const MESSAGE_VERSION: &str = "MCC-MLDSA65-v1";

/// Accepts a signature with or without padding.
const BASE64_URL: GeneralPurpose = GeneralPurpose::new(
    &URL_SAFE,
    GeneralPurposeConfig::new().with_encode_padding(false).with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// What a signature header claims.
#[derive(Debug, PartialEq, Eq)]
pub struct SignedClaim {
    pub key_id: String,
    /// Milliseconds since the epoch, as the clock of the game server read it.
    pub timestamp: i64,
    pub nonce: String,
    pub signature: Vec<u8>,
}

/// What a signature covers.
pub struct SignedRequest<'a> {
    pub method: &'a str,
    /// The path and query exactly as sent.
    pub path: &'a str,
    pub timestamp: i64,
    pub nonce: &'a str,
    pub body_sha256: &'a str,
}

impl SignedRequest<'_> {
    /// The exact bytes a game server signs.
    fn message(&self) -> Vec<u8> {
        let Self { method, path, timestamp, nonce, body_sha256 } = self;
        let method = method.to_uppercase();
        format!("{MESSAGE_VERSION}\n{method}\n{path}\n{timestamp}\n{nonce}\n{body_sha256}").into_bytes()
    }

    /// Whether `signature` is the one of this request under `public_key`. A malformed key or
    /// signature is a failed verification and no server error.
    pub fn is_signed_by(&self, public_key: &[u8], signature: &[u8]) -> bool {
        let Ok(public_key) =
            public_key.try_into().map_err(drop).and_then(|key| PublicKey::try_from_bytes(key).map_err(drop))
        else {
            return false;
        };
        signature.try_into().is_ok_and(|signature| public_key.verify(&self.message(), &signature, &[]))
    }
}

/// Reads a signature header, or nothing when it is not a well formed one.
pub fn parse_signature_header(header: &str) -> Option<SignedClaim> {
    let (mut key, mut ts, mut nonce, mut sig) = (None, None, None, None);
    for part in header.strip_prefix(SIGNATURE_SCHEME)?.strip_prefix(' ')?.split(',') {
        let (name, value) = part.trim().split_once('=')?;
        if value.is_empty() || value.contains(char::is_whitespace) {
            return None;
        }
        match name {
            "key" => key = Some(value),
            "ts" => ts = Some(value),
            "nonce" => nonce = Some(value),
            "sig" => sig = Some(value),
            _ => return None,
        }
    }
    let (ts, nonce) = (ts?, nonce?);
    let is_millis = (1..=15).contains(&ts.len()) && ts.bytes().all(|b| b.is_ascii_digit());
    let is_url_safe = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
    let is_nonce = (16..=64).contains(&nonce.len()) && nonce.bytes().all(is_url_safe);
    if !is_millis || !is_nonce {
        return None;
    }
    Some(SignedClaim {
        key_id: key?.to_owned(),
        timestamp: ts.parse().ok()?,
        nonce: nonce.to_owned(),
        signature: BASE64_URL.decode(sig?).ok()?,
    })
}

/// The header of a signed request. The plugins do this in Java, and the tests do it here.
pub fn sign_request(key: &KeyMaterial, request: &SignedRequest<'_>) -> Result<String, String> {
    let signature = key.private_key().try_sign(&request.message(), &[])?;
    let (id, ts, nonce) = (&key.id, request.timestamp, request.nonce);
    Ok(format!("{SIGNATURE_SCHEME} key={id},ts={ts},nonce={nonce},sig={}", BASE64_URL.encode(signature)))
}

#[cfg(test)]
mod tests {
    use base64::engine::general_purpose::STANDARD;

    use super::*;

    /// Made by `@noble/post-quantum`, which signed for the TypeScript server and its tests.
    const VECTOR: &str = include_str!("noble-signature.json");

    #[test]
    fn verifies_a_signature_another_implementation_made() {
        let vector: serde_json::Value = serde_json::from_str(VECTOR).unwrap();
        let text = |name: &str| vector[name].as_str().unwrap();
        let key = KeyMaterial::parse(text("key")).unwrap();
        assert_eq!(STANDARD.encode(key.public_key()), text("public_key"));

        let claim = parse_signature_header(text("authorization")).unwrap();
        assert_eq!(claim.key_id, key.id);
        let request = |path| SignedRequest {
            method: "put",
            path,
            timestamp: claim.timestamp,
            nonce: &claim.nonce,
            body_sha256: text("body_sha256"),
        };
        assert!(request(text("path")).is_signed_by(&key.public_key(), &claim.signature));
        assert!(!request("/another").is_signed_by(&key.public_key(), &claim.signature));
        assert!(!request(text("path")).is_signed_by(&key.public_key(), &[1, 2, 3]));
        assert!(!request(text("path")).is_signed_by(&[], &claim.signature));
    }

    #[test]
    fn reads_a_well_formed_header_and_refuses_anything_else() {
        let header = "MCC-MLDSA65 key=abc,ts=1700000000000, nonce=AAAAAAAAAAAAAAAAAAAAAA,sig=AQID";
        let claim = parse_signature_header(header).unwrap();
        assert_eq!((claim.key_id.as_str(), claim.timestamp), ("abc", 1_700_000_000_000));
        assert_eq!(claim.signature, [1, 2, 3]);
        for wrong in [
            "Bearer x",
            "MCC-MLDSA65 key=abc,ts=1,nonce=short,sig=AQID",
            "MCC-MLDSA65 key=abc,ts=1700000000000,sig=AQID",
            "MCC-MLDSA65 key=abc,ts=x,nonce=AAAAAAAAAAAAAAAAAAAAAA,sig=AQID",
        ] {
            assert_eq!(parse_signature_header(wrong), None);
        }
    }
}
