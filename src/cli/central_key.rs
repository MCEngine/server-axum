//! Issues, lists and revokes scoped central keys: `server-axum central-key create lobby-1 mcrealm,mcpass`.

use std::sync::LazyLock;

use regex::Regex;

use crate::modules::central::keys::{ApiKeyRecord, ApiKeyService, parse_scopes};

pub const USAGE: &str = "Usage:
  central-key create <name> <scopes>   scopes: comma separated families or *
  central-key list
  central-key revoke <name>";

static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[A-Za-z0-9][A-Za-z0-9_.-]{0,63}$").expect("a pattern"));

#[derive(Debug, PartialEq, Eq)]
pub enum CentralKeyCommand {
    Create { name: String, scopes: Vec<String> },
    List,
    Revoke { name: String },
}

fn name_of(raw: Option<&String>) -> Result<String, String> {
    raw.filter(|name| NAME.is_match(name))
        .cloned()
        .ok_or_else(|| "A key name is 1 to 64 letters, digits, \".\", \"_\" or \"-\".".to_owned())
}

impl CentralKeyCommand {
    /// Reads the arguments after `central-key`, or says why they make no command.
    pub fn parse(arguments: &[String]) -> Result<Self, String> {
        let argument = |index| arguments.get(index);
        match argument(0).map(String::as_str) {
            Some("create") => {
                let name = name_of(argument(1))?;
                Ok(Self::Create { name, scopes: parse_scopes(argument(2).map_or("", String::as_str))? })
            }
            Some("list") => Ok(Self::List),
            Some("revoke") => Ok(Self::Revoke { name: name_of(argument(1))? }),
            _ => Err(USAGE.to_owned()),
        }
    }

    /// Runs the command and gives the lines to print.
    pub async fn run(self, keys: &ApiKeyService) -> Result<Vec<String>, String> {
        match self {
            Self::Create { name, scopes } => {
                let issued = keys.issue(&name, &scopes).await.map_err(|error| error.to_string())?;
                let issued = issued.ok_or_else(|| format!("A key named {name} already exists."))?;
                let scopes = scopes.join(",");
                let notice = format!("Created {name} ({scopes}). Copy the key now, it is not shown again:");
                Ok(vec![notice, issued.key])
            }
            Self::List => {
                let all = keys.list().await.map_err(|error| error.to_string())?;
                Ok(if all.is_empty() { vec!["No keys.".to_owned()] } else { all.iter().map(describe).collect() })
            }
            Self::Revoke { name } => match keys.revoke(&name).await.map_err(|error| error.to_string())? {
                true => Ok(vec![format!("Revoked {name}.")]),
                false => Err(format!("No active key is named {name}.")),
            },
        }
    }
}

fn describe(key: &ApiKeyRecord) -> String {
    let state = key.revoked_at.map_or("active".to_owned(), |at| format!("revoked {at}"));
    let used = key.last_used_at.map_or("never".to_owned(), |at| at.to_string());
    format!("{}\t{}\t{}\t{state}\tlast used {used}", key.name, key.id, key.scopes.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(arguments: &[&str]) -> Result<CentralKeyCommand, String> {
        CentralKeyCommand::parse(&arguments.iter().map(|&argument| argument.to_owned()).collect::<Vec<_>>())
    }

    #[test]
    fn parses_create_list_and_revoke_and_refuses_anything_else() {
        let scopes = vec!["mcrealm".to_owned(), "mcmultiverse".to_owned()];
        let create = CentralKeyCommand::Create { name: "lobby-1".to_owned(), scopes };
        assert_eq!(parse(&["create", "lobby-1", "mcrealm,mcmultiverse"]), Ok(create));
        assert_eq!(parse(&["list"]), Ok(CentralKeyCommand::List));
        assert_eq!(parse(&["revoke", "lobby-1"]), Ok(CentralKeyCommand::Revoke { name: "lobby-1".to_owned() }));
        assert_eq!(parse(&["create", "lobby-1"]).unwrap_err(), "Give at least one scope.");
        assert!(parse(&["create", "../x", "*"]).unwrap_err().starts_with("A key name is"));
        assert_eq!(parse(&[]).unwrap_err(), USAGE);
    }
}
