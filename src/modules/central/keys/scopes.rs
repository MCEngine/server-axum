//! What an issued key opens.

/// One family of routes, which is one prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CentralScope {
    Identity,
    Economy,
    Mcagents,
    Mcmembership,
    McagentsChat,
    Mcpackage,
    Mclog,
    Mcstory,
    Mcmultiverse,
    Mcrealm,
    Mcpass,
    Mcbackpack,
    Mcachievement,
    Mcparty,
    Mcquest,
    Mclibs,
}

/// Grants every family.
pub const EVERY_SCOPE: &str = "*";

impl CentralScope {
    pub const ALL: [Self; 16] = [
        Self::Identity,
        Self::Economy,
        Self::Mcagents,
        Self::Mcmembership,
        Self::McagentsChat,
        Self::Mcpackage,
        Self::Mclog,
        Self::Mcstory,
        Self::Mcmultiverse,
        Self::Mcrealm,
        Self::Mcpass,
        Self::Mcbackpack,
        Self::Mcachievement,
        Self::Mcparty,
        Self::Mcquest,
        Self::Mclibs,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Identity => "identity",
            Self::Economy => "economy",
            Self::Mcagents => "mcagents",
            Self::Mcmembership => "mcmembership",
            Self::McagentsChat => "mcagents-chat",
            Self::Mcpackage => "mcpackage",
            Self::Mclog => "mclog",
            Self::Mcstory => "mcstory",
            Self::Mcmultiverse => "mcmultiverse",
            Self::Mcrealm => "mcrealm",
            Self::Mcpass => "mcpass",
            Self::Mcbackpack => "mcbackpack",
            Self::Mcachievement => "mcachievement",
            Self::Mcparty => "mcparty",
            Self::Mcquest => "mcquest",
            Self::Mclibs => "mclibs",
        }
    }
}

/// Splits a comma separated list, refusing an empty one or an unknown family.
pub fn parse_scopes(raw: &str) -> Result<Vec<String>, String> {
    let known: Vec<_> = CentralScope::ALL.iter().map(|scope| scope.name()).chain([EVERY_SCOPE]).collect();
    let mut scopes: Vec<String> = Vec::new();
    for scope in raw.split(',').map(str::trim).filter(|scope| !scope.is_empty()) {
        if !scopes.iter().any(|seen| seen == scope) {
            scopes.push(scope.to_owned());
        }
    }
    if scopes.is_empty() {
        return Err("Give at least one scope.".to_owned());
    }
    let unknown: Vec<_> = scopes.iter().map(String::as_str).filter(|scope| !known.contains(scope)).collect();
    if !unknown.is_empty() {
        return Err(format!("Unknown scope: {}. Known: {}.", unknown.join(", "), known.join(", ")));
    }
    Ok(scopes)
}

/// Whether a key that holds `scopes` may call a route of `scope`.
pub fn grants(scopes: &[String], scope: CentralScope) -> bool {
    scopes.iter().any(|held| held == EVERY_SCOPE || held == scope.name())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_comma_separated_list_and_refuses_unknown_families() {
        assert_eq!(parse_scopes("mcrealm, mcpass,mcrealm").unwrap(), ["mcrealm", "mcpass"]);
        assert_eq!(parse_scopes("*").unwrap(), ["*"]);
        assert_eq!(parse_scopes("").unwrap_err(), "Give at least one scope.");
        assert!(parse_scopes("mcrealm,nope").unwrap_err().starts_with("Unknown scope: nope. Known: identity, "));
    }

    #[test]
    fn grants_a_family_by_name_or_by_the_wildcard() {
        assert!(grants(&["mcrealm".to_owned()], CentralScope::Mcrealm));
        assert!(!grants(&["mcrealm".to_owned()], CentralScope::Economy));
        assert!(grants(&["*".to_owned()], CentralScope::Economy));
    }

    /// Every family at once has to fit the column that stores the list.
    #[test]
    fn a_list_of_every_family_can_be_stored() {
        let every: Vec<_> = CentralScope::ALL.iter().map(|scope| scope.name()).collect();
        assert!(every.join(",").len() <= 255);
    }
}
