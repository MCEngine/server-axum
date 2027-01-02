//! Every statement about saved prompts.

use serde::{Deserialize, Serialize};

use super::super::Owner;
use crate::db::{Db, Error, Sql, insert, sql, update};
use crate::util::clock::Timestamp;

#[derive(Deserialize, Serialize)]
pub struct Prompt {
    account_type: String,
    account_uuid: String,
    prompt_id: String,
    prompt: String,
    /// Names with commas between them.
    tools: String,
    created_at: Timestamp,
    updated_at: Timestamp,
}

const PROMPT: &str =
    "select account_type, account_uuid, prompt_id, prompt, tools, created_at, updated_at from mcagents_prompts";
const OWNED: &str = "account_type = ? and account_uuid = ?";

fn one(statement: &str, owner: &Owner, id: &str) -> Sql {
    let owned = sql(format!("{statement}{OWNED} and prompt_id = ?"));
    owned.bind(&owner.account_type).bind(&owner.account_uuid).bind(id)
}

/// Saves a prompt unless there is one of that id, and answers the stored one.
pub async fn ensure(
    db: &Db,
    owner: &Owner,
    id: &str,
    prompt: &str,
    tools: &str,
    at: Timestamp,
) -> Result<Prompt, Error> {
    let row = insert("mcagents_prompts")
        .set("account_type", &owner.account_type)
        .set("account_uuid", &owner.account_uuid)
        .set("prompt_id", id)
        .set("prompt", prompt)
        .set("tools", tools)
        .set("created_at", at)
        .set("updated_at", at)
        .or_ignore(&["account_type", "account_uuid", "prompt_id"]);
    db.execute(row).await?;
    db.fetch_one(one(&format!("{PROMPT} where "), owner, id)).await
}

pub async fn find(db: &Db, owner: &Owner, id: &str) -> Result<Option<Prompt>, Error> {
    db.fetch_optional(one(&format!("{PROMPT} where "), owner, id)).await
}

pub async fn list(db: &Db, owner: &Owner) -> Result<Vec<Prompt>, Error> {
    let query = sql(format!("{PROMPT} where {OWNED} order by prompt_id"));
    db.fetch_all(query.bind(&owner.account_type).bind(&owner.account_uuid)).await
}

pub async fn set_tools(db: &Db, owner: &Owner, id: &str, tools: &str, at: Timestamp) -> Result<(), Error> {
    let change = update("mcagents_prompts", one("", owner, id)).set("tools", tools).set("updated_at", at);
    db.execute(change).await.map(drop)
}

pub async fn change(db: &Db, owner: &Owner, id: &str, prompt: &str, tools: &str, at: Timestamp) -> Result<(), Error> {
    let row = update("mcagents_prompts", one("", owner, id)).set("prompt", prompt).set("tools", tools);
    db.execute(row.set("updated_at", at)).await.map(drop)
}

pub async fn delete(db: &Db, owner: &Owner, id: &str) -> Result<(), Error> {
    db.execute(one("delete from mcagents_prompts where ", owner, id)).await.map(drop)
}
