//! Which software each game server ran, and since when.

use serde::Deserialize;
use serde_json::Value;

use super::tables::ActivityTables;
use crate::db::{Db, Error, insert, sql};

/// Adds a row only when the server runs something else than before, so there are few.
pub async fn save(
    db: &Db,
    tables: &ActivityTables,
    server_id: &str,
    server_type: &str,
    since: i64,
) -> Result<(), Error> {
    #[derive(Deserialize)]
    struct Last {
        server_type: String,
    }
    let last = sql(format!("select server_type from {} where server_id = ?", tables.server_type))
        .bind(server_id)
        .push(" order by since_at desc limit 1");
    if db.fetch_optional::<Last>(last).await?.is_some_and(|last| last.server_type == server_type) {
        return Ok(());
    }
    let row =
        insert(tables.server_type).set("server_id", server_id).set("since_at", since).set("server_type", server_type);
    db.execute(row.or_ignore(&["server_id", "since_at"])).await?;
    Ok(())
}

/// The newest rows first.
pub async fn newest(db: &Db, tables: &ActivityTables, limit: i64) -> Result<Vec<Value>, Error> {
    let rows = sql(format!("select server_id, since_at, server_type from {}", tables.server_type))
        .push(" order by since_at desc, server_id limit ?")
        .bind(limit);
    db.fetch_all(rows).await
}
