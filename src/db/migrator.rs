//! Applies the migrations a database does not have yet.
//!
//! The bookkeeping is Kysely's, table for table, so a database the TypeScript server
//! created goes on where it stopped.

use serde::Deserialize;
use sqlx::Error;

use crate::config::DatabaseProvider;
use crate::db::connection::{Db, Tx};
use crate::db::provider::render_migration;
use crate::db::statement::{insert, sql};
use crate::util::clock::{Clock, SystemClock};

macro_rules! migrations {
    ($($name:literal),+ $(,)?) => {
        /// Every migration in order. The name is stored, so it never changes.
        const MIGRATIONS: &[(&str, &str)] = &[$(($name, include_str!(concat!("migrations/", $name, ".sql")))),+];
    };
}

migrations![
    "001-initial",
    "002-news",
    "003-central-identity",
    "004-central-economy",
    "005-central-mcagents",
    "006-central-network-data",
    "007-central-knowledge",
    "008-central-mcstory",
    "009-mcstory-accounts",
    "010-central-universe",
    "011-central-api-keys",
    "012-world-access",
    "013-account-membership",
    "014-realm-access",
    "015-realm-instances",
    "016-world-bundles",
    "017-skill-items",
    "018-central-mcpass",
    "019-central-mcbackpack",
    "020-central-mcachievement",
    "021-account-type-length",
    "022-central-long-texts",
    "023-economy-operations",
    "024-backpack-lock",
    "025-mclog-created-index",
    "026-mirrored-files",
    "027-skill-codes",
    "028-world-drop-on-death",
    "029-realm-universes",
    "030-session-reuse",
    "031-account-names",
    "032-chat-session-plugin",
    "033-plugin-settings",
    "034-agent-modes",
    "035-central-mcparty",
    "036-agent-limits",
    "037-central-item-parcels",
    "038-central-activity",
    "039-personal-world-limit",
    "040-server-type",
    "041-plugin-log",
    "042-central-mcmembership-titles",
    "043-central-mcachievement-definitions",
    "044-central-mcpass-names",
    "045-central-mcstory-definitions",
    "046-central-profession-wears",
    "048-central-mcquest",
    "049-central-mcquest-clears",
    "050-central-identity-keys",
    "051-central-membership-history",
    "052-central-plugin-statistic",
    "053-central-mcpass-rewards",
    "054-central-mcagents-modalities",
];

/// Keys the TypeScript server locks with too, so the two never migrate at once.
const POSTGRES_LOCK: i64 = 3_853_314_791_062_309_107;
const MYSQL_LOCK: &str = "ea586330-2c93-47c8-908d-981d9d270f9d";
const LOCK_TIMEOUT_SECONDS: i64 = 60 * 60;

/// Runs every pending migration and answers their names. A second call applies nothing.
pub async fn migrate_to_latest(db: &Db) -> Result<Vec<&'static str>, String> {
    migrate(db, MIGRATIONS).await
}

/// Runs the pending migrations up to and including `last`, for a test that needs an
/// older schema.
pub async fn migrate_to(db: &Db, last: &str) -> Result<Vec<&'static str>, String> {
    let count = MIGRATIONS.iter().take_while(|(name, _)| *name <= last).count();
    migrate(db, &MIGRATIONS[..count]).await
}

async fn migrate(db: &Db, migrations: &[(&'static str, &str)]) -> Result<Vec<&'static str>, String> {
    let failed = |error: Error| format!("Migration failed: {error}");
    // One transaction for all of them, so a failure leaves the schema as it was. MySQL
    // commits at every schema change, and gets one connection to hold the lock with.
    let tx = db.begin().await.map_err(failed)?;
    lock(&tx).await.map_err(failed)?;
    let result = apply(&tx, migrations).await;
    unlock(&tx).await.map_err(failed)?;
    if result.is_ok() {
        tx.commit().await.map_err(failed)?;
    }
    result
}

async fn apply(tx: &Tx, migrations: &[(&'static str, &str)]) -> Result<Vec<&'static str>, String> {
    #[derive(Deserialize)]
    struct Applied {
        name: String,
    }

    let failed = |error: Error| format!("Migration failed: {error}");
    create_bookkeeping(tx).await.map_err(failed)?;
    let applied: Vec<Applied> =
        tx.fetch_all(sql("select name from kysely_migration order by timestamp, name")).await.map_err(failed)?;
    for (index, Applied { name }) in applied.iter().enumerate() {
        match migrations.get(index) {
            Some((expected, _)) if expected == name => {}
            _ if migrations.iter().any(|(known, _)| known == name) => {
                return Err(format!("corrupted migrations: {name} was applied out of order"));
            }
            _ => return Err(format!("corrupted migrations: previously executed migration {name} is missing")),
        }
    }
    let mut names = Vec::new();
    for (name, file) in &migrations[applied.len()..] {
        run(tx, name, file).await.map_err(|error| format!("Migration failed at {name}: {error}"))?;
        names.push(*name);
    }
    Ok(names)
}

async fn run(tx: &Tx, name: &str, file: &str) -> Result<(), Error> {
    for statement in render_migration(file, tx.provider()) {
        tx.execute(sql(statement)).await?;
    }
    tx.execute(insert("kysely_migration").set("name", name).set("timestamp", SystemClock.now().to_string())).await?;
    Ok(())
}

async fn create_bookkeeping(tx: &Tx) -> Result<(), Error> {
    tx.execute(sql("create table if not exists kysely_migration \
                    (name varchar(255) not null primary key, timestamp varchar(255) not null)"))
        .await?;
    tx.execute(sql("create table if not exists kysely_migration_lock \
                    (id varchar(255) not null primary key, is_locked integer default 0 not null)"))
        .await?;
    tx.execute(insert("kysely_migration_lock").set("id", "migration_lock").set("is_locked", 0).or_ignore(&["id"]))
        .await?;
    Ok(())
}

/// Waits until no other server migrates this database. SQLite locks its file by itself.
async fn lock(tx: &Tx) -> Result<(), Error> {
    match tx.provider() {
        DatabaseProvider::Sqlite => Ok(()),
        DatabaseProvider::Postgresql => {
            tx.execute(sql("select pg_advisory_xact_lock(?)").bind(POSTGRES_LOCK)).await.map(drop)
        }
        DatabaseProvider::Mysql | DatabaseProvider::Mariadb => {
            #[derive(Deserialize)]
            struct Lock {
                answer: Option<i64>,
            }
            let lock = sql("select get_lock(?, ?) as answer").bind(MYSQL_LOCK).bind(LOCK_TIMEOUT_SECONDS);
            // A wait that ends without the lock is an answer and no error.
            match tx.fetch_one::<Lock>(lock).await?.answer {
                Some(1) => Ok(()),
                _ => Err(Error::Protocol("another server is still migrating this database".to_owned())),
            }
        }
    }
}

/// PostgreSQL releases its lock with the transaction.
async fn unlock(tx: &Tx) -> Result<(), Error> {
    match tx.provider() {
        DatabaseProvider::Sqlite | DatabaseProvider::Postgresql => Ok(()),
        DatabaseProvider::Mysql | DatabaseProvider::Mariadb => {
            tx.execute(sql("select release_lock(?)").bind(MYSQL_LOCK)).await.map(drop)
        }
    }
}
