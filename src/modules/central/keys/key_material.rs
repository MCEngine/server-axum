//! The one string an operator stores: `mcc_<id>.<seed>`.

use std::sync::LazyLock;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use fips204::ml_dsa_65::{KG, PrivateKey};
use fips204::traits::{KeyGen, SerDes};
use regex::Regex;
use uuid::Uuid;

static KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^mcc_([0-9a-f-]{36})\.([A-Za-z0-9_-]{43})$").expect("a pattern"));

/// The id of an issued key, and the seed its whole ML-DSA-65 key pair comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyMaterial {
    pub id: String,
    pub seed: [u8; 32],
}

impl KeyMaterial {
    pub fn generate() -> Self {
        Self { id: Uuid::new_v4().to_string(), seed: rand::random() }
    }

    /// The parts of a key, or nothing when the text is no key.
    pub fn parse(key: &str) -> Option<Self> {
        let parts = KEY.captures(key.trim())?;
        let seed = URL_SAFE_NO_PAD.decode(&parts[2]).ok()?.try_into().ok()?;
        Some(Self { id: parts[1].to_owned(), seed })
    }

    /// The key as its owner keeps it. It starts with `mcc_`, so a scan finds a leaked one.
    pub fn format(&self) -> String {
        format!("mcc_{}.{}", self.id, URL_SAFE_NO_PAD.encode(self.seed))
    }

    pub fn public_key(&self) -> Vec<u8> {
        KG::keygen_from_seed(&self.seed).0.into_bytes().to_vec()
    }

    pub fn private_key(&self) -> PrivateKey {
        KG::keygen_from_seed(&self.seed).1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_survives_being_written_down() {
        let material = KeyMaterial::generate();
        assert_eq!(KeyMaterial::parse(&format!(" {}\n", material.format())), Some(material));
        assert_eq!(KeyMaterial::parse("mcc_x.y"), None);
    }
}
