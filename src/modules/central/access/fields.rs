//! Reading access rules from a request.

use std::sync::LazyLock;

use regex::Regex;

use super::decision::AccessRule;
use crate::error::Result;
use crate::http::{Fields, JsonBody, Validated};
use crate::modules::central::http::{AccountKey, account_type, uuid};

static MEMBERSHIP_TYPE: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[a-z][a-z0-9_]{0,49}$").expect("a pattern"));

pub fn membership_type(field: Validated<'_, String>) -> Validated<'_, String> {
    field.matches(&MEMBERSHIP_TYPE, "Not a membership type.")
}

/// A body that is one rule.
pub fn rule(body: &JsonBody) -> Result<AccessRule> {
    let mut fields = body.fields();
    let rule = read_rule(&mut fields)?;
    fields.finish()?;
    Ok(rule)
}

/// A body that holds every rule of a place.
pub fn rules(body: &JsonBody) -> Result<Vec<AccessRule>> {
    let mut fields = body.fields();
    let rules = fields.field("rules").list().max(200).each(|item| item.object(read_rule).required()).required();
    fields.strict();
    fields.finish()?;
    let mut distinct = Vec::new();
    for rule in rules {
        let rule = rule?;
        if !distinct.contains(&rule) {
            distinct.push(rule);
        }
    }
    Ok(distinct)
}

fn read_rule(fields: &mut Fields<'_>) -> Result<AccessRule> {
    let kind = fields.discriminator("rule", &["require", "allow", "deny"])?;
    let rule = if kind == "require" {
        AccessRule::Require { membership_type: membership_type(fields.text("membership_type")).required() }
    } else {
        let account = AccountKey {
            account_type: account_type(fields.text("account_type")).required(),
            account_uuid: uuid(fields.text("account_uuid")).required(),
        };
        if kind == "allow" { AccessRule::Allow(account) } else { AccessRule::Deny(account) }
    };
    fields.strict();
    Ok(rule)
}
