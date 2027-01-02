//! Every statement about stories and achievements.

use serde::{Deserialize, Serialize};

use crate::db::{Db, Error, Sql, insert, sql, update};
use crate::modules::central::http::AccountKey;
use crate::util::clock::Timestamp;

/// A story. One about the world and no account has neither a type nor a UUID.
#[derive(Deserialize, Serialize)]
pub struct Story {
    id: String,
    title: String,
    content: String,
    account_uuid: Option<String>,
    source: String,
    created_at: Timestamp,
    account_type: Option<String>,
}

pub struct NewStory {
    pub title: String,
    pub content: String,
    pub account_type: Option<String>,
    pub account_uuid: Option<String>,
    pub source: String,
}

#[derive(Deserialize, Serialize)]
pub struct Achievement {
    account_type: String,
    account_uuid: String,
    achievement_key: String,
    title: String,
    description: String,
    source: String,
    awarded_at: Timestamp,
}

pub struct NewAchievement {
    pub title: String,
    pub description: String,
    pub source: String,
}

const STORY: &str = "select id, title, content, account_uuid, source, created_at, account_type from mcstory_stories";
/// Each award with the title and description of its key.
const ACHIEVEMENT: &str = "select account_type, account_uuid, achievement_key, title, description, source, awarded_at \
                           from mcstory_achievements join mcstory_achievement_types using (achievement_key) \
                           where account_type = ? and account_uuid = ?";

/// Whether the id was free.
pub async fn add_story(db: &Db, id: &str, story: &NewStory, at: Timestamp) -> Result<bool, Error> {
    let row = insert("mcstory_stories")
        .set("id", id)
        .set("title", &story.title)
        .set("content", &story.content)
        .set("account_type", story.account_type.as_deref())
        .set("account_uuid", story.account_uuid.as_deref())
        .set("source", &story.source)
        .set("created_at", at);
    db.insert_if_new(row).await
}

pub async fn story(db: &Db, id: &str) -> Result<Option<Story>, Error> {
    db.fetch_optional(sql(STORY).push(" where id = ?").bind(id)).await
}

/// Replaces everything but the id and the time of a story, when there is one.
pub async fn edit_story(db: &Db, id: &str, edit: NewStory) -> Result<(), Error> {
    let change = update("mcstory_stories", sql("id = ?").bind(id))
        .set("title", edit.title)
        .set("content", edit.content)
        .set("account_type", edit.account_type)
        .set("account_uuid", edit.account_uuid)
        .set("source", edit.source);
    db.execute(change).await.map(drop)
}

/// The newest stories, of everybody or of one account.
pub async fn newest_stories(db: &Db, account: Option<&AccountKey>, limit: i64) -> Result<Vec<Story>, Error> {
    let query = match account {
        None => sql(STORY),
        Some(account) => of(sql(STORY).push(" where account_type = ? and account_uuid = ?"), account),
    };
    db.fetch_all(query.push(" order by created_at desc, id desc limit ?").bind(limit)).await
}

fn of(query: Sql, account: &AccountKey) -> Sql {
    query.bind(&account.account_type).bind(&account.account_uuid)
}

/// Whether the award was new. The first one stays, and the first title and description of a key.
pub async fn award(
    db: &Db,
    account: &AccountKey,
    key: &str,
    new: &NewAchievement,
    at: Timestamp,
) -> Result<bool, Error> {
    let definition = insert("mcstory_achievement_types")
        .set("achievement_key", key)
        .set("title", &new.title)
        .set("description", &new.description);
    db.insert_if_new(definition).await?;
    let row = insert("mcstory_achievements")
        .set("account_type", &account.account_type)
        .set("account_uuid", &account.account_uuid)
        .set("achievement_key", key)
        .set("source", &new.source)
        .set("awarded_at", at);
    db.insert_if_new(row).await
}

pub async fn achievement(db: &Db, account: &AccountKey, key: &str) -> Result<Achievement, Error> {
    db.fetch_one(of(sql(ACHIEVEMENT), account).push(" and achievement_key = ?").bind(key)).await
}

/// The achievements of an account, the oldest first.
pub async fn achievements(db: &Db, account: &AccountKey) -> Result<Vec<Achievement>, Error> {
    db.fetch_all(of(sql(ACHIEVEMENT), account).push(" order by awarded_at, achievement_key")).await
}

/// Whether there was a story to delete.
pub async fn delete_story(db: &Db, id: &str) -> Result<bool, Error> {
    Ok(db.execute(sql("delete from mcstory_stories where id = ?").bind(id)).await? > 0)
}

/// Deletes an achievement with every award of it. Whether there was one.
pub async fn delete_achievement(db: &Db, key: &str) -> Result<bool, Error> {
    db.execute(sql("delete from mcstory_achievements where achievement_key = ?").bind(key)).await?;
    Ok(db.execute(sql("delete from mcstory_achievement_types where achievement_key = ?").bind(key)).await? > 0)
}

/// Renames an achievement for every holder. Without a description the old one stays.
/// Whether there was one.
pub async fn retitle_achievement(db: &Db, key: &str, title: &str, description: Option<&str>) -> Result<bool, Error> {
    let found = sql("select achievement_key from mcstory_achievement_types where achievement_key = ?").bind(key);
    if db.fetch_optional::<serde_json::Value>(found).await?.is_none() {
        return Ok(false);
    }
    let change = update("mcstory_achievement_types", sql("achievement_key = ?").bind(key))
        .set("title", title)
        .set_some("description", description);
    db.execute(change).await.map(|_| true)
}
