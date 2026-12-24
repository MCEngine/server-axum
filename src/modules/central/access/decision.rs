//! Whether an account may enter a world or a realm.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::modules::central::http::AccountKey;

/// One rule, as a request, an answer and a row write it: `require` lets in the holders of a
/// membership type, `allow` and `deny` name one account.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "rule", rename_all = "lowercase")]
pub enum AccessRule {
    Require { membership_type: String },
    Allow(AccountKey),
    Deny(AccountKey),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccessDecision {
    Allowed { via: &'static str },
    Refused { reason: &'static str, required_membership: Vec<String> },
}

pub struct AccessQuestion<'a> {
    pub is_open: bool,
    pub rules: &'a [AccessRule],
    pub account: &'a AccountKey,
    /// The membership type the account holds now.
    pub membership: Option<&'a str>,
}

impl AccessQuestion<'_> {
    /// A closed place refuses everyone. A `deny` beats everything else, an `allow` beats the
    /// required membership, and without a `require` the place is open to all.
    pub fn decide(&self) -> AccessDecision {
        let required_membership = self.required_membership();
        if !self.is_open {
            return AccessDecision::Refused { reason: "closed", required_membership };
        }
        if self.rules.contains(&AccessRule::Deny(self.account.clone())) {
            return AccessDecision::Refused { reason: "denied", required_membership };
        }
        if self.rules.contains(&AccessRule::Allow(self.account.clone())) {
            return AccessDecision::Allowed { via: "allowed" };
        }
        if required_membership.is_empty() {
            return AccessDecision::Allowed { via: "open" };
        }
        if required_membership.iter().any(|required| Some(required.as_str()) == self.membership) {
            return AccessDecision::Allowed { via: "membership" };
        }
        AccessDecision::Refused { reason: "membership_required", required_membership }
    }

    fn required_membership(&self) -> Vec<String> {
        let required = |rule: &AccessRule| match rule {
            AccessRule::Require { membership_type } => Some(membership_type.clone()),
            _ => None,
        };
        self.rules.iter().filter_map(required).collect()
    }
}

impl AccessDecision {
    pub fn view(&self) -> Value {
        match self {
            Self::Allowed { via } => json!({ "allowed": true, "via": via }),
            Self::Refused { reason, required_membership } => {
                json!({ "allowed": false, "reason": reason, "required_membership": required_membership })
            }
        }
    }
}
