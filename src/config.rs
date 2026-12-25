//! Every environment variable this server reads, validated once at startup.
//!
//! A missing or malformed value stops the process with the name of the key, instead of
//! surfacing at the first request that needs it. What each key means is documented in
//! `wiki/environments/env.md`.

use std::net::IpAddr;
use std::path::PathBuf;

use url::Url;

use crate::util::ids::is_ulid;
use crate::util::logger::LogLevel;
use crate::util::{checks, js};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Environment {
    Development,
    Test,
    Production,
}

impl Environment {
    pub fn name(self) -> &'static str {
        match self {
            Self::Development => "development",
            Self::Test => "test",
            Self::Production => "production",
        }
    }
}

/// Which SQL engine runs. Separate from the URL, because a MySQL URL and a MariaDB URL
/// look the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatabaseProvider {
    Sqlite,
    Postgresql,
    Mysql,
    Mariadb,
}

impl DatabaseProvider {
    pub fn name(self) -> &'static str {
        match self {
            Self::Sqlite => "sqlite",
            Self::Postgresql => "postgresql",
            Self::Mysql => "mysql",
            Self::Mariadb => "mariadb",
        }
    }
}

/// The account an evaluation signs in with. Present only when it was turned on.
#[derive(Clone, Debug)]
pub struct DemoAccount {
    pub handle: String,
    pub email: String,
    pub password: String,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub environment: Environment,
    pub port: u16,
    pub log_level: LogLevel,

    pub database_provider: DatabaseProvider,
    pub database_url: String,

    pub jwt_secret: String,
    pub access_token_ttl_seconds: i64,
    pub refresh_token_ttl_seconds: i64,

    pub storage_dir: PathBuf,

    /// How many proxies in front of the server append to `X-Forwarded-For`.
    pub trusted_proxy_hops: usize,
    pub registration_enabled: bool,

    /// Ids of the accounts that may write news. Empty means nobody.
    pub news_authors: Vec<String>,
    pub demo_account: Option<DemoAccount>,

    /// The master key of the central plugin routes. Without it only issued keys open them.
    pub central_key: Option<String>,
    /// Costly requests of one key: questions to the brain and searches.
    pub central_rate_limit_per_minute: u32,
    pub central_world_bundle_max_bytes: u64,

    pub central_agent_model: String,
    pub central_embedding_model: String,
    pub central_openrouter_url: String,
    pub central_agent_max_steps: u32,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        Self::load(|key| std::env::var(key).ok())
    }

    /// Validates what `lookup` answers. The error names every offending key.
    pub fn load(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let mut env = Reader { lookup, problems: Vec::new() };
        let config = Self {
            environment: env.choice(
                "NODE_ENV",
                Environment::Production,
                &[
                    ("development", Environment::Development),
                    ("test", Environment::Test),
                    ("production", Environment::Production),
                ],
            ),
            port: env.integer("PORT", 3000, 1, 65_535) as u16,
            log_level: env.choice(
                "LOG_LEVEL",
                LogLevel::Info,
                &[
                    ("debug", LogLevel::Debug),
                    ("info", LogLevel::Info),
                    ("warn", LogLevel::Warn),
                    ("error", LogLevel::Error),
                    ("silent", LogLevel::Silent),
                ],
            ),
            database_provider: env.choice(
                "DATABASE_PROVIDER",
                DatabaseProvider::Sqlite,
                &[
                    ("sqlite", DatabaseProvider::Sqlite),
                    ("postgresql", DatabaseProvider::Postgresql),
                    ("mysql", DatabaseProvider::Mysql),
                    ("mariadb", DatabaseProvider::Mariadb),
                ],
            ),
            database_url: env.text("DATABASE_URL", "file:./dev.sqlite", 1, usize::MAX),
            jwt_secret: env.required_text("JWT_SECRET", 32),
            access_token_ttl_seconds: env.positive("ACCESS_TOKEN_TTL_SECONDS", 900),
            refresh_token_ttl_seconds: env.positive("REFRESH_TOKEN_TTL_SECONDS", 60 * 60 * 24 * 30),
            storage_dir: env.text("STORAGE_DIR", "./storage", 1, usize::MAX).into(),
            trusted_proxy_hops: env.integer("TRUSTED_PROXY_HOPS", 0, 0, 10) as usize,
            registration_enabled: env.choice("REGISTRATION_ENABLED", true, &[("true", true), ("false", false)]),
            news_authors: env.account_ids("NEWS_AUTHORS"),
            demo_account: env.demo_account(),
            central_key: env.central_key(),
            central_rate_limit_per_minute: env.integer("MCCENTRAL_RATE_LIMIT_PER_MINUTE", 60, 1, 1_000_000) as u32,
            central_world_bundle_max_bytes: env.integer("MCCENTRAL_WORLD_BUNDLE_MAX_MB", 1024, 1, 65_536) as u64
                * 1024
                * 1024,
            central_agent_model: env.text("CENTRAL_AGENT_MODEL", "openrouter/free", 1, usize::MAX),
            central_embedding_model: env
                .text("CENTRAL_EMBEDDING_MODEL", "openai/text-embedding-3-small", 1, usize::MAX)
                .to_lowercase(),
            central_openrouter_url: env.url("CENTRAL_OPENROUTER_URL", "https://openrouter.ai/api/v1"),
            central_agent_max_steps: env.integer("CENTRAL_AGENT_MAX_STEPS", 5, 1, 20) as u32,
        };
        // Reserved for an OAuth redirect this server does not issue yet, so it is only checked.
        env.url("PANEL_ORIGIN", "http://localhost:5173");

        if env.problems.is_empty() {
            Ok(config)
        } else {
            Err(format!("Invalid environment configuration:\n{}", env.problems.join("\n")))
        }
    }

    /// The path of the SQLite file, `DATABASE_URL` without its `file:` prefix.
    pub fn sqlite_file(&self) -> &str {
        self.database_url.strip_prefix("file:").unwrap_or(&self.database_url)
    }

    /// Whether the database is on another machine and its address does not say how much of
    /// its certificate to check. The drivers then encrypt when they can and check nothing.
    pub fn leaves_database_tls_open(&self) -> bool {
        let Ok(url) = Url::parse(&self.database_url) else { return false };
        let Some(host) = url.host_str() else { return false };
        let address = host.trim_matches(['[', ']']).parse::<IpAddr>();
        let is_here = host.is_empty() || host == "localhost" || address.is_ok_and(|address| address.is_loopback());
        !is_here && !url.query_pairs().any(|(key, _)| key == "sslmode" || key == "ssl-mode")
    }

    pub fn is_production(&self) -> bool {
        self.environment == Environment::Production
    }
}

/// Reads keys and collects what is wrong with them. A bad key reads as its default, and
/// the configuration is refused at the end.
struct Reader<F> {
    lookup: F,
    problems: Vec<String>,
}

impl<F: Fn(&str) -> Option<String>> Reader<F> {
    fn problem(&mut self, key: &str, message: impl std::fmt::Display) {
        self.problems.push(format!("  {key}: {message}"));
    }

    fn choice<T: Copy>(&mut self, key: &str, default: T, options: &[(&str, T)]) -> T {
        let Some(value) = (self.lookup)(key) else { return default };
        if let Some((_, option)) = options.iter().find(|(name, _)| *name == value) {
            return *option;
        }
        let names: Vec<_> = options.iter().map(|(name, _)| format!("'{name}'")).collect();
        self.problem(key, format!("Invalid enum value. Expected {}, received '{value}'", names.join(" | ")));
        default
    }

    fn integer(&mut self, key: &str, default: i64, min: i64, max: i64) -> i64 {
        let Some(number) = self.whole_number(key) else { return default };
        if number < min as f64 {
            self.problem(key, format!("Number must be greater than or equal to {min}"));
        } else if number > max as f64 {
            self.problem(key, format!("Number must be less than or equal to {max}"));
        }
        number as i64
    }

    fn positive(&mut self, key: &str, default: i64) -> i64 {
        let Some(number) = self.whole_number(key) else { return default };
        if number <= 0.0 {
            self.problem(key, "Number must be greater than 0");
        }
        // Capped far past any lifetime, so adding it to a moment cannot overflow.
        (number as i64).min(100 * 366 * 24 * 60 * 60)
    }

    fn whole_number(&mut self, key: &str) -> Option<f64> {
        let number = js::number(&(self.lookup)(key)?);
        if number.is_nan() {
            self.problem(key, "Expected number, received nan");
            return None;
        }
        if number.fract() != 0.0 || number.is_infinite() {
            self.problem(key, "Expected integer, received float");
            return None;
        }
        Some(number)
    }

    fn text(&mut self, key: &str, default: &str, min: usize, max: usize) -> String {
        let value = (self.lookup)(key).unwrap_or_else(|| default.to_owned());
        self.check_length(key, &value, min, max);
        value
    }

    fn required_text(&mut self, key: &str, min: usize) -> String {
        match (self.lookup)(key) {
            Some(value) => {
                self.check_length(key, &value, min, usize::MAX);
                value
            }
            None => {
                self.problem(key, "Required");
                String::new()
            }
        }
    }

    fn check_length(&mut self, key: &str, value: &str, min: usize, max: usize) {
        let length = js::length(value);
        if length < min {
            self.problem(key, format!("String must contain at least {min} character(s)"));
        } else if length > max {
            self.problem(key, format!("String must contain at most {max} character(s)"));
        }
    }

    fn url(&mut self, key: &str, default: &str) -> String {
        let value = (self.lookup)(key).unwrap_or_else(|| default.to_owned());
        if !checks::is_url(&value) {
            self.problem(key, "Invalid url");
        }
        value
    }

    fn account_ids(&mut self, key: &str) -> Vec<String> {
        let list = (self.lookup)(key).unwrap_or_default();
        let ids: Vec<_> = list.split(',').map(js::trim).filter(|id| !id.is_empty()).map(str::to_owned).collect();
        if let Some(wrong) = ids.iter().find(|id| !is_ulid(id)) {
            self.problem(key, format!("'{wrong}' is no account id. Read the id at /api/v1/accounts/{{handle}}"));
        }
        ids
    }

    fn demo_account(&mut self) -> Option<DemoAccount> {
        let enabled = self.choice("DEMO_ACCOUNT_ENABLED", false, &[("true", true), ("false", false)]);
        let account = DemoAccount {
            handle: self.text("DEMO_ACCOUNT_HANDLE", "demo", 2, 39),
            email: self.text("DEMO_ACCOUNT_EMAIL", "demo@mcengine.local", 0, usize::MAX),
            password: self.text("DEMO_ACCOUNT_PASSWORD", "demo-password-1234", 12, usize::MAX),
        };
        if !checks::is_email(&account.email) {
            self.problem("DEMO_ACCOUNT_EMAIL", "Invalid email");
        }
        enabled.then_some(account)
    }

    /// An empty value counts as unset, because that is what a `token: ""` placeholder sends.
    fn central_key(&mut self) -> Option<String> {
        let key = (self.lookup)("MCCENTRAL_SERVER_API_KEY")?;
        let key = js::trim(&key);
        if key.is_empty() {
            return None;
        }
        self.check_length("MCCENTRAL_SERVER_API_KEY", key, 32, usize::MAX);
        Some(key.to_owned())
    }
}

/// A valid configuration with the given keys on top.
#[cfg(test)]
pub fn test_config(overrides: &[(&str, &str)]) -> Config {
    try_test_config(overrides).expect("a valid configuration")
}

#[cfg(test)]
fn try_test_config(overrides: &[(&str, &str)]) -> Result<Config, String> {
    let secret = "a".repeat(32);
    Config::load(|key| {
        let given = overrides.iter().find(|(name, _)| *name == key).map(|(_, value)| (*value).to_owned());
        given.or_else(|| (key == "JWT_SECRET").then(|| secret.clone()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_defaults_for_everything_optional() {
        let config = test_config(&[]);
        assert_eq!(config.environment, Environment::Production);
        assert_eq!(config.port, 3000);
        assert_eq!(config.database_provider, DatabaseProvider::Sqlite);
        assert_eq!(config.sqlite_file(), "./dev.sqlite");
        assert_eq!(config.refresh_token_ttl_seconds, 2_592_000);
        assert!(config.demo_account.is_none());
        assert!(config.news_authors.is_empty());
    }

    #[test]
    fn reads_what_it_is_given() {
        let config = test_config(&[
            ("PORT", "8080"),
            ("NEWS_AUTHORS", " 01J8ZK3V7QYB2M4N6P8R0S1T2W, "),
            ("CENTRAL_EMBEDDING_MODEL", "OpenAI/X"),
            ("MCCENTRAL_WORLD_BUNDLE_MAX_MB", "2"),
        ]);
        assert_eq!(config.port, 8080);
        assert_eq!(config.news_authors, ["01J8ZK3V7QYB2M4N6P8R0S1T2W"]);
        assert_eq!(config.central_embedding_model, "openai/x");
        assert_eq!(config.central_world_bundle_max_bytes, 2 * 1024 * 1024);
    }

    #[test]
    fn names_every_offending_key() {
        for (key, value, message) in [
            ("PORT", "not-a-port", "Expected number, received nan"),
            ("PORT", "0", "Number must be greater than or equal to 1"),
            ("PORT", "80.5", "Expected integer, received float"),
            ("JWT_SECRET", "short", "String must contain at least 32 character(s)"),
            ("MCCENTRAL_SERVER_API_KEY", "short", "String must contain at least 32 character(s)"),
            ("NEWS_AUTHORS", "editor", "'editor' is no account id. Read the id at /api/v1/accounts/{handle}"),
            ("ACCESS_TOKEN_TTL_SECONDS", "0", "Number must be greater than 0"),
            ("PANEL_ORIGIN", "nowhere", "Invalid url"),
            ("DEMO_ACCOUNT_EMAIL", "nobody", "Invalid email"),
            (
                "DATABASE_PROVIDER",
                "mongodb",
                "Invalid enum value. Expected 'sqlite' | 'postgresql' | 'mysql' | 'mariadb', received 'mongodb'",
            ),
        ] {
            let error = try_test_config(&[(key, value)]).unwrap_err();
            assert_eq!(error, format!("Invalid environment configuration:\n  {key}: {message}"));
        }
        assert!(Config::load(|_| None).unwrap_err().ends_with("  JWT_SECRET: Required"));
    }

    #[test]
    fn counts_an_empty_central_key_as_unset() {
        assert_eq!(test_config(&[]).central_key, None);
        assert_eq!(test_config(&[("MCCENTRAL_SERVER_API_KEY", "   ")]).central_key, None);
        let key = "x".repeat(32);
        assert_eq!(test_config(&[("MCCENTRAL_SERVER_API_KEY", &key)]).central_key, Some(key));
    }

    #[test]
    fn knows_a_remote_database_that_says_nothing_about_its_certificate() {
        for (url, is_open) in [
            ("file:./dev.sqlite", false),
            ("postgres://u:p@localhost/db", false),
            ("mysql://u:p@127.0.0.1:3306/db", false),
            ("postgres://u:p@[::1]/db", false),
            ("postgres://u:p@db.example.com/db", true),
            ("mysql://u:p@10.0.0.2/db?ssl-mode=VERIFY_IDENTITY", false),
            ("postgres://u:p@db.example.com/db?sslmode=verify-full", false),
        ] {
            assert_eq!(test_config(&[("DATABASE_URL", url)]).leaves_database_tls_open(), is_open, "{url}");
        }
    }

    #[test]
    fn turns_the_demo_account_on_only_for_the_word_true() {
        assert!(test_config(&[("DEMO_ACCOUNT_ENABLED", "false")]).demo_account.is_none());
        let demo = test_config(&[("DEMO_ACCOUNT_ENABLED", "true")]).demo_account.unwrap();
        assert_eq!((demo.handle.as_str(), demo.email.as_str()), ("demo", "demo@mcengine.local"));
        assert!(try_test_config(&[("DEMO_ACCOUNT_ENABLED", "yes")]).is_err());
    }
}
