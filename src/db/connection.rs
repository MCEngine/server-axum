//! Running statements on a pool or inside a transaction.

use std::ops::Deref;
use std::sync::Arc;

use serde::de::DeserializeOwned;
use serde_json::{Map, Value as Json};
use sqlx::mysql::MySqlPool;
use sqlx::postgres::PgPool;
use sqlx::sqlite::SqlitePool;
use sqlx::{AssertSqlSafe, Column, Error, Row};
use tokio::sync::Mutex;

use crate::config::{Config, DatabaseProvider};
use crate::db::engine::{mysql, postgres, sqlite};
use crate::db::statement::{Insert, Sql, Statement, sql};

/// A database, or a transaction on one. Cloning is cheap and shares it.
#[derive(Clone)]
pub struct Db {
    provider: DatabaseProvider,
    connection: Connection,
}

#[derive(Clone)]
enum Connection {
    Pool(Pool),
    /// Empty once the transaction ended.
    Transaction(Arc<Mutex<Option<Transaction>>>),
}

#[derive(Clone)]
enum Pool {
    Sqlite(SqlitePool),
    Postgres(PgPool),
    Mysql(MySqlPool),
}

enum Transaction {
    Sqlite(sqlx::Transaction<'static, sqlx::Sqlite>),
    Postgres(sqlx::Transaction<'static, sqlx::Postgres>),
    Mysql(sqlx::Transaction<'static, sqlx::MySql>),
}

/// Runs the same code with the driver module and the executor of the current connection.
macro_rules! with_driver {
    ($db:expr, |$driver:ident, $executor:ident| $body:expr) => {
        match &$db.connection {
            Connection::Pool(Pool::Sqlite(pool)) => {
                use sqlite as $driver;
                let $executor = pool;
                $body
            }
            Connection::Pool(Pool::Postgres(pool)) => {
                use postgres as $driver;
                let $executor = pool;
                $body
            }
            Connection::Pool(Pool::Mysql(pool)) => {
                use mysql as $driver;
                let $executor = pool;
                $body
            }
            Connection::Transaction(transaction) => match transaction.lock().await.as_mut() {
                Some(Transaction::Sqlite(transaction)) => {
                    use sqlite as $driver;
                    let $executor = &mut **transaction;
                    $body
                }
                Some(Transaction::Postgres(transaction)) => {
                    use postgres as $driver;
                    let $executor = &mut **transaction;
                    $body
                }
                Some(Transaction::Mysql(transaction)) => {
                    use mysql as $driver;
                    let $executor = &mut **transaction;
                    $body
                }
                None => Err(misuse("the transaction is over")),
            },
        }
    };
}

/// A statement ready for its driver.
macro_rules! query {
    ($driver:ident, $statement:expr) => {{
        let Sql { text, values } = $statement;
        values.into_iter().fold(sqlx::query(AssertSqlSafe(text)), $driver::bind)
    }};
}

impl Db {
    /// Opens the configured database. Nothing connects before the first statement.
    pub fn open(config: &Config) -> Result<Self, Error> {
        let provider = config.database_provider;
        let pool = match provider {
            DatabaseProvider::Sqlite => Pool::Sqlite(sqlite::connect(config)),
            DatabaseProvider::Postgresql => Pool::Postgres(postgres::connect(config)?),
            DatabaseProvider::Mysql | DatabaseProvider::Mariadb => Pool::Mysql(mysql::connect(config)?),
        };
        Ok(Self { provider, connection: Connection::Pool(pool) })
    }

    pub fn provider(&self) -> DatabaseProvider {
        self.provider
    }

    /// Runs a statement and answers how many rows it touched. An update counts the rows
    /// it found, also those that already held the new values.
    pub async fn execute(&self, statement: impl Statement) -> Result<u64, Error> {
        let statement = self.prepare(statement)?;
        with_driver!(self, |driver, executor| {
            Ok(query!(driver, statement).execute(executor).await?.rows_affected())
        })
    }

    /// Every row, read into `T` by column name.
    pub async fn fetch_all<T: DeserializeOwned>(&self, statement: impl Statement) -> Result<Vec<T>, Error> {
        let statement = self.prepare(statement)?;
        let rows: Vec<Map<String, Json>> = with_driver!(self, |driver, executor| {
            let rows = query!(driver, statement).fetch_all(executor).await?;
            rows.iter()
                .map(|row| {
                    let cell = |(index, column)| {
                        let name = Column::name(column);
                        Ok((name.to_owned(), driver::decode(row, index, name)?))
                    };
                    row.columns().iter().enumerate().map(cell).collect()
                })
                .collect::<Result<_, Error>>()
        })?;
        rows.into_iter()
            .map(|row| serde_json::from_value(Json::Object(row)).map_err(|error| Error::Decode(error.into())))
            .collect()
    }

    /// The first row, if there is one.
    pub async fn fetch_optional<T: DeserializeOwned>(&self, statement: impl Statement) -> Result<Option<T>, Error> {
        Ok(self.fetch_all(statement).await?.into_iter().next())
    }

    /// Exactly one row, such as a count. No row is an error.
    pub async fn fetch_one<T: DeserializeOwned>(&self, statement: impl Statement) -> Result<T, Error> {
        self.fetch_optional(statement).await?.ok_or(Error::RowNotFound)
    }

    /// Inserts one row unless its unique key is taken, and answers whether it did.
    ///
    /// Not for a transaction: PostgreSQL gives up on one after a refused statement.
    pub async fn insert_if_new(&self, row: Insert) -> Result<bool, Error> {
        match self.execute(row).await {
            Err(Error::Database(error)) if error.is_unique_violation() => Ok(false),
            result => result.map(|_| true),
        }
    }

    /// Inserts one row and answers the number the database gave its `id`.
    pub async fn insert_serial(&self, row: Insert) -> Result<i64, Error> {
        #[derive(serde::Deserialize)]
        struct Inserted {
            id: i64,
        }

        if !matches!(self.provider, DatabaseProvider::Mysql | DatabaseProvider::Mariadb) {
            let row = row.render(self.provider).push(" returning id");
            return Ok(self.fetch_one::<Inserted>(row).await?.id);
        }
        let statement = self.prepare(row)?;
        // MySQL has no `returning`, and reports the number with the result.
        let result = match &self.connection {
            Connection::Pool(Pool::Mysql(pool)) => query!(mysql, statement).execute(pool).await?,
            Connection::Transaction(transaction) => match transaction.lock().await.as_mut() {
                Some(Transaction::Mysql(transaction)) => query!(mysql, statement).execute(&mut **transaction).await?,
                _ => return Err(misuse("the transaction is over")),
            },
            Connection::Pool(_) => return Err(misuse("the provider and the driver differ")),
        };
        i64::try_from(result.last_insert_id()).map_err(|error| Error::Decode(error.into()))
    }

    /// Starts a transaction. Everything that belongs to it must run on the answer: SQLite
    /// has one connection, so a statement on `self` would wait for the transaction to end.
    pub async fn begin(&self) -> Result<Tx, Error> {
        let transaction = match &self.connection {
            Connection::Pool(Pool::Sqlite(pool)) => Transaction::Sqlite(pool.begin().await?),
            Connection::Pool(Pool::Postgres(pool)) => Transaction::Postgres(pool.begin().await?),
            Connection::Pool(Pool::Mysql(pool)) => Transaction::Mysql(pool.begin().await?),
            Connection::Transaction(_) => return Err(misuse("a transaction cannot start inside another")),
        };
        let connection = Connection::Transaction(Arc::new(Mutex::new(Some(transaction))));
        Ok(Tx(Self { provider: self.provider, connection }))
    }

    /// Fails when the database is unreachable.
    pub async fn ping(&self) -> Result<(), Error> {
        self.fetch_one::<Json>(sql("select 1 as one")).await.map(drop)
    }

    pub async fn close(&self) {
        match &self.connection {
            Connection::Pool(Pool::Sqlite(pool)) => pool.close().await,
            Connection::Pool(Pool::Postgres(pool)) => pool.close().await,
            Connection::Pool(Pool::Mysql(pool)) => pool.close().await,
            Connection::Transaction(_) => {}
        }
    }

    /// The text this provider reads: PostgreSQL numbers its placeholders.
    fn prepare(&self, statement: impl Statement) -> Result<Sql, Error> {
        let mut statement = statement.render(self.provider);
        let parts: Vec<&str> = statement.text.split('?').collect();
        if parts.len() != statement.values.len() + 1 {
            return Err(misuse(&format!("{} values for: {}", statement.values.len(), statement.text)));
        }
        if self.provider == DatabaseProvider::Postgresql {
            let numbered = parts.iter().enumerate().skip(1).map(|(number, part)| format!("${number}{part}"));
            statement.text = std::iter::once(parts[0].to_owned()).chain(numbered).collect();
        }
        Ok(statement)
    }
}

/// An open transaction, used like the database it came from. Dropping it rolls back.
pub struct Tx(Db);

impl Tx {
    pub async fn commit(self) -> Result<(), Error> {
        let Connection::Transaction(transaction) = &self.0.connection else { return Ok(()) };
        match transaction.lock().await.take() {
            Some(Transaction::Sqlite(transaction)) => transaction.commit().await,
            Some(Transaction::Postgres(transaction)) => transaction.commit().await,
            Some(Transaction::Mysql(transaction)) => transaction.commit().await,
            None => Err(misuse("the transaction is over")),
        }
    }
}

impl Deref for Tx {
    type Target = Db;

    fn deref(&self) -> &Db {
        &self.0
    }
}

fn misuse(message: &str) -> Error {
    Error::Protocol(message.to_owned())
}
