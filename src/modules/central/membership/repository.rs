//! Every statement about titles and memberships.

use serde::{Deserialize, Serialize};

use crate::db::{Db, Error, Sql, insert, is_unique_violation, sql, update};
use crate::util::clock::Timestamp;

pub struct Owner {
    pub account_type: String,
    pub account_uuid: String,
}

#[derive(Deserialize, Serialize)]
pub struct Title {
    pub id: String,
    pub name: String,
    pub display_name: String,
    pub texture: Option<String>,
    pub created_at: Timestamp,
}

/// The plugin calls the end `ended_time`, and the name of the title `type`.
#[derive(Deserialize, Serialize)]
pub struct Membership {
    account_type: String,
    account_uuid: String,
    title_id: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(rename(serialize = "ended_time"))]
    ended_at: Option<Timestamp>,
    updated_at: Timestamp,
}

const TITLE: &str = "select id, name, display_name, texture, created_at from mcmembership_titles";
const MEMBERSHIP: &str = "select m.account_type, m.account_uuid, m.title_id, t.name as type, m.ended_at, m.updated_at \
     from mcmembership_memberships m join mcmembership_titles t on t.id = m.title_id";
const KEY: &str = "account_type = ? and account_uuid = ? and title_id = ?";
const ACCOUNT_KEY: &str = "m.account_type = ? and m.account_uuid = ?";
/// How many ended memberships one request archives. The rest waits for the next one.
const EXPIRE_BATCH: u32 = 500;

fn of(statement: String, owner: &Owner) -> Sql {
    sql(statement).bind(&owner.account_type).bind(&owner.account_uuid)
}

pub async fn titles(db: &Db) -> Result<Vec<Title>, Error> {
    db.fetch_all(sql(format!("{TITLE} order by name"))).await
}

pub async fn title(db: &Db, id: &str) -> Result<Option<Title>, Error> {
    db.fetch_optional(sql(format!("{TITLE} where id = ?")).bind(id)).await
}

/// False when the name or the id is taken.
pub async fn create_title(db: &Db, title: &Title) -> Result<bool, Error> {
    let row = insert("mcmembership_titles")
        .set("id", &title.id)
        .set("name", &title.name)
        .set("display_name", &title.display_name)
        .set("texture", title.texture.as_ref())
        .set("created_at", title.created_at);
    db.insert_if_new(row).await
}

/// False when another title has the name.
pub async fn update_title(
    db: &Db,
    id: &str,
    name: &str,
    display_name: &str,
    texture: Option<&String>,
) -> Result<bool, Error> {
    let change = sql("update mcmembership_titles set name = ?, display_name = ?, texture = ? where id = ?")
        .bind(name)
        .bind(display_name)
        .bind(texture)
        .bind(id);
    match db.execute(change).await {
        Err(error) if is_unique_violation(&error) => Ok(false),
        result => result.map(|_| true),
    }
}

/// Deletes a title nobody holds and archives its ended memberships. False when
/// it is held, or there is none.
pub async fn delete_title(db: &Db, id: &str, at: Timestamp) -> Result<bool, Error> {
    let tx = db.begin().await?;
    let held = sql(format!("{MEMBERSHIP} where m.title_id = ? and (m.ended_at is null or m.ended_at > ?) limit 1"));
    if tx.fetch_optional::<Membership>(held.bind(id).bind(at)).await?.is_some() {
        return Ok(false);
    }
    let archive =
        sql("insert into mcmembership_archived (account_type, account_uuid, title_id, ended_at, archived_at) \
         select account_type, account_uuid, title_id, ended_at, ? from mcmembership_memberships where title_id = ?");
    tx.execute(archive.bind(at).bind(id)).await?;
    tx.execute(sql("delete from mcmembership_memberships where title_id = ?").bind(id)).await?;
    let deleted = tx.execute(sql("delete from mcmembership_titles where id = ?").bind(id)).await? == 1;
    if deleted {
        tx.commit().await?;
    }
    Ok(deleted)
}

/// The memberships of a title that have not ended.
pub async fn holders(db: &Db, id: &str, limit: u32, at: Timestamp) -> Result<Vec<Membership>, Error> {
    let held = format!(
        "{MEMBERSHIP} where m.title_id = ? and (m.ended_at is null or m.ended_at > ?) order by m.account_uuid limit {limit}"
    );
    db.fetch_all(sql(held).bind(id).bind(at)).await
}

pub async fn save(
    db: &Db,
    owner: &Owner,
    title_id: &str,
    ended_at: Option<Timestamp>,
    at: Timestamp,
) -> Result<(), Error> {
    let row = insert("mcmembership_memberships")
        .set("account_type", &owner.account_type)
        .set("account_uuid", &owner.account_uuid)
        .set("title_id", title_id)
        .set("ended_at", ended_at)
        .set("updated_at", at)
        .or_update(&["account_type", "account_uuid", "title_id"], &["ended_at", "updated_at"]);
    db.execute(row).await?;
    Ok(())
}

pub async fn find(db: &Db, owner: &Owner, title_id: &str) -> Result<Option<Membership>, Error> {
    let one = format!("{MEMBERSHIP} where {ACCOUNT_KEY} and m.title_id = ?");
    db.fetch_optional(of(one, owner).bind(title_id)).await
}

pub async fn list(db: &Db, owner: &Owner) -> Result<Vec<Membership>, Error> {
    db.fetch_all(of(format!("{MEMBERSHIP} where {ACCOUNT_KEY} order by t.name"), owner)).await
}

/// Moves a membership to the archive. False when there was none, or, with
/// `ended_by`, when it had not ended by then.
pub async fn archive(
    db: &Db,
    owner: &Owner,
    title_id: &str,
    ended_by: Option<Timestamp>,
    at: Timestamp,
) -> Result<bool, Error> {
    let mut key = of(KEY.to_owned(), owner).bind(title_id);
    if let Some(end) = ended_by {
        key = key.push(" and ended_at <= ?").bind(end);
    }
    let tx = db.begin().await?;
    // Locks the row, so of two servers that archive it at once only one finds it.
    let lock = update("mcmembership_memberships", key).set("updated_at", at);
    if tx.execute(lock).await? == 0 {
        return Ok(false);
    }
    let copy = sql("insert into mcmembership_archived (account_type, account_uuid, title_id, ended_at, archived_at) \
         select account_type, account_uuid, title_id, ended_at, ? from mcmembership_memberships where ")
    .push(KEY);
    tx.execute(copy.bind(at).bind(&owner.account_type).bind(&owner.account_uuid).bind(title_id)).await?;
    let delete = of(format!("delete from mcmembership_memberships where {KEY}"), owner).bind(title_id);
    tx.execute(delete).await?;
    tx.commit().await?;
    Ok(true)
}

/// Archives memberships that have ended and answers the ones this call archived.
pub async fn expire(db: &Db, at: Timestamp) -> Result<Vec<Membership>, Error> {
    let ended = format!("{MEMBERSHIP} where m.ended_at <= ? limit {EXPIRE_BATCH}");
    let mut archived = Vec::new();
    for row in db.fetch_all::<Membership>(sql(ended).bind(at)).await? {
        let owner = Owner { account_type: row.account_type.clone(), account_uuid: row.account_uuid.clone() };
        if archive(db, &owner, &row.title_id, Some(at), at).await? {
            archived.push(row);
        }
    }
    Ok(archived)
}
