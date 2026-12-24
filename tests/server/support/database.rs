//! A fresh, migrated database for one test, on each provider that is there.

use std::path::Path;

use server_axum::config::{Config, DatabaseProvider};
use server_axum::db::{self, Db, sql};
use server_axum::util::ids::ulid;
use tempfile::TempDir;

/// Runs a test on SQLite, and on PostgreSQL, MySQL and MariaDB when `TEST_POSTGRES_URL`,
/// `TEST_MYSQL_URL` and `TEST_MARIADB_URL` name a server that may create databases.
///
/// The parameter is anything that implements `OnDatabase`:
///
/// ```ignore
/// every_database! {
///     async fn keeps_a_story(server: TestServer) { ... }
/// }
/// ```
macro_rules! every_database {
    ($(async fn $name:ident($argument:ident: $kind:ty) $body:block)+) => {$(
        mod $name {
            #[allow(unused_imports)]
            use super::*;
            use server_axum::config::DatabaseProvider;
            use $crate::support::database::OnDatabase;

            async fn test($argument: $kind) $body

            async fn run(provider: DatabaseProvider) {
                if let Some(argument) = <$kind as OnDatabase>::open(provider).await {
                    test(argument).await;
                }
            }

            #[tokio::test]
            async fn sqlite() {
                run(DatabaseProvider::Sqlite).await;
            }

            #[tokio::test]
            async fn postgresql() {
                run(DatabaseProvider::Postgresql).await;
            }

            #[tokio::test]
            async fn mysql() {
                run(DatabaseProvider::Mysql).await;
            }

            #[tokio::test]
            async fn mariadb() {
                run(DatabaseProvider::Mariadb).await;
            }
        }
    )+};
}
pub(crate) use every_database;

/// Something a test receives for a provider, or nothing when that server is not there.
pub trait OnDatabase: Sized {
    fn open(provider: DatabaseProvider) -> impl Future<Output = Option<Self>> + Send;
}

/// A database of its own that disappears with this value.
pub struct TestDatabase {
    pub db: Db,
    pub provider: DatabaseProvider,
    pub url: String,
    _directory: TempDir,
    cleanup: Option<Cleanup>,
}

struct Cleanup {
    provider: DatabaseProvider,
    server_url: String,
    statement: String,
}

pub const PROVIDERS: [DatabaseProvider; 4] =
    [DatabaseProvider::Sqlite, DatabaseProvider::Postgresql, DatabaseProvider::Mysql, DatabaseProvider::Mariadb];

impl OnDatabase for TestDatabase {
    async fn open(provider: DatabaseProvider) -> Option<Self> {
        let database = Self::empty(provider).await?;
        db::migrate_to_latest(&database.db).await.expect("the migrations apply");
        Some(database)
    }
}

impl TestDatabase {
    /// A database without a single table, for a test about migrations.
    pub async fn empty(provider: DatabaseProvider) -> Option<Self> {
        let directory = TempDir::new().expect("a temporary directory");
        let (url, cleanup) = match provider {
            DatabaseProvider::Sqlite => (format!("file:{}", directory.path().join("test.sqlite").display()), None),
            DatabaseProvider::Postgresql => on_server(provider, "TEST_POSTGRES_URL", " with (force)").await?,
            DatabaseProvider::Mysql => on_server(provider, "TEST_MYSQL_URL", "").await?,
            DatabaseProvider::Mariadb => on_server(provider, "TEST_MARIADB_URL", "").await?,
        };
        let db = Db::open(&config(provider, &url, directory.path())).expect("a valid address");
        Some(Self { db, provider, url, _directory: directory, cleanup })
    }

    /// MySQL 8 reads a reference in a column definition and ignores it.
    pub fn enforces_references(&self) -> bool {
        self.provider != DatabaseProvider::Mysql
    }

    /// The configuration of a server on this database, with other keys on top.
    pub fn config(&self, overrides: &[(&str, &str)]) -> Config {
        let storage = self._directory.path().join("storage");
        let mut keys = vec![
            ("DATABASE_PROVIDER", self.provider.name()),
            ("DATABASE_URL", &self.url),
            ("STORAGE_DIR", storage.to_str().expect("a readable path")),
        ];
        keys.extend(overrides);
        load(&keys)
    }
}

async fn on_server(provider: DatabaseProvider, variable: &str, force: &str) -> Option<(String, Option<Cleanup>)> {
    let server_url = std::env::var(variable).ok()?;
    let name = format!("server_axum_test_{}", ulid().to_lowercase());
    run_on_server(provider, &server_url, format!("create database {name}")).await;
    let (server, _) = server_url.rsplit_once('/').expect("an address that names a database");
    let statement = format!("drop database {name}{force}");
    Some((format!("{server}/{name}"), Some(Cleanup { provider, server_url: server_url.clone(), statement })))
}

async fn run_on_server(provider: DatabaseProvider, url: &str, statement: String) {
    let server = Db::open(&config(provider, url, Path::new("."))).expect("a valid address");
    server.execute(sql(statement)).await.expect("the test server answers");
    server.close().await;
}

impl Drop for TestDatabase {
    /// The runtime of the test cannot be waited on here, so the drop has its own.
    fn drop(&mut self) {
        let Some(Cleanup { provider, server_url, statement }) = self.cleanup.take() else { return };
        let dropped = std::thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("a runtime")
                .block_on(run_on_server(provider, &server_url, statement));
        });
        let _ = dropped.join();
    }
}

fn config(provider: DatabaseProvider, url: &str, storage: &Path) -> Config {
    load(&[
        ("DATABASE_PROVIDER", provider.name()),
        ("DATABASE_URL", url),
        ("STORAGE_DIR", storage.to_str().expect("a readable path")),
    ])
}

/// A configuration for tests: silent, with a secret, and nothing read from the environment.
pub fn load(keys: &[(&str, &str)]) -> Config {
    let defaults = [("NODE_ENV", "test"), ("LOG_LEVEL", "silent"), ("JWT_SECRET", "test-secret-that-is-long-enough!!")];
    Config::load(|key| {
        let last = defaults.iter().chain(keys).rev().find(|(name, _)| *name == key);
        last.map(|(_, value)| (*value).to_owned())
    })
    .expect("a valid configuration")
}
