//! Every time an account got a title, and how that ended.

use serde::{Deserialize, Serialize};

use super::repository::{KEY, Owner};
use crate::db::{Db, Error, Sql, Tx, insert, sql};
use crate::util::clock::Timestamp;

/// Which rows to read. Everything that is left out counts.
pub struct Filter {
    pub account_type: Option<String>,
    pub account_uuid: Option<String>,
    pub title_id: Option<String>,
    pub limit: u32,
}

/// One time an account got a title. `title` is its name now, or the last one of a deleted title.
#[derive(Deserialize, Serialize)]
pub struct Receipt {
    account_type: String,
    account_uuid: String,
    title_id: String,
    title: String,
    received_at: Timestamp,
    ends_at: Option<Timestamp>,
    ended_at: Option<Timestamp>,
    end_reason: Option<String>,
    given_by: Option<String>,
}

/// How many times an account got a title.
#[derive(Deserialize, Serialize)]
pub struct Count {
    account_type: String,
    account_uuid: String,
    title_id: String,
    title: String,
    times: i64,
    first_at: Timestamp,
    last_at: Timestamp,
}

const FROM: &str = "from mcmembership_history h left join mcmembership_titles t on t.id = h.title_id";

/// Writes that the account got the title. What it held of it before ends here.
pub async fn add(
    tx: &Tx,
    owner: &Owner,
    title: (&str, &str),
    ends_at: Option<Timestamp>,
    given_by: Option<&String>,
    at: Timestamp,
) -> Result<(), Error> {
    end(tx, owner, title.0, "replaced", at).await?;
    let row = insert("mcmembership_history")
        .set("account_type", &owner.account_type)
        .set("account_uuid", &owner.account_uuid)
        .set("title_id", title.0)
        .set("title_name", title.1)
        .set("received_at", at)
        .set("ends_at", ends_at)
        .set("given_by", given_by);
    tx.execute(row).await?;
    Ok(())
}

/// Ends what the account holds of the title: `expired` at its own end when that has passed, else `reason` now.
pub async fn end(tx: &Tx, owner: &Owner, title_id: &str, reason: &str, at: Timestamp) -> Result<(), Error> {
    let key = |change: Sql| change.bind(&owner.account_type).bind(&owner.account_uuid).bind(title_id);
    tx.execute(key(sql(format!("{EXPIRED} and {KEY}")).bind(at))).await?;
    let rest = format!("update mcmembership_history set ended_at = ?, end_reason = ? where ended_at is null and {KEY}");
    tx.execute(key(sql(rest).bind(at).bind(reason))).await?;
    Ok(())
}

const EXPIRED: &str = "update mcmembership_history set ended_at = ends_at, end_reason = 'expired' \
     where ended_at is null and ends_at <= ?";

/// Ends every time of the title that is past its end.
pub async fn expire_title(tx: &Tx, title_id: &str, at: Timestamp) -> Result<(), Error> {
    tx.execute(sql(format!("{EXPIRED} and title_id = ?")).bind(at).bind(title_id)).await?;
    Ok(())
}

fn filtered(select: String, filter: &Filter) -> Sql {
    let mut statement = sql(select);
    let fields = [
        ("account_type", &filter.account_type),
        ("account_uuid", &filter.account_uuid),
        ("title_id", &filter.title_id),
    ];
    for (column, value) in fields {
        if let Some(value) = value {
            statement = statement.push(&format!(" and h.{column} = ?")).bind(value);
        }
    }
    statement
}

/// The newest first.
pub async fn receipts(db: &Db, filter: &Filter) -> Result<Vec<Receipt>, Error> {
    let select = format!(
        "select h.account_type, h.account_uuid, h.title_id, coalesce(t.name, h.title_name) as title, h.received_at, \
         h.ends_at, h.ended_at, h.end_reason, h.given_by {FROM} where 1 = 1"
    );
    let order = format!(" order by h.received_at desc, h.id desc limit {}", filter.limit);
    db.fetch_all(filtered(select, filter).push(&order)).await
}

/// The most times first.
pub async fn counts(db: &Db, filter: &Filter) -> Result<Vec<Count>, Error> {
    let select = format!(
        "select h.account_type, h.account_uuid, h.title_id, coalesce(t.name, max(h.title_name)) as title, \
         count(*) as times, min(h.received_at) as first_at, max(h.received_at) as last_at {FROM} where 1 = 1"
    );
    let group = format!(
        " group by h.account_type, h.account_uuid, h.title_id, t.name order by count(*) desc, max(h.received_at) desc \
         limit {}",
        filter.limit
    );
    db.fetch_all(filtered(select, filter).push(&group)).await
}
