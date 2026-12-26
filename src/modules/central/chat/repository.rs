//! Every statement about chat sessions.

use serde::{Deserialize, Serialize};

use crate::db::{Db, Error, insert, sql};
use crate::util::clock::Timestamp;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
}

#[derive(Deserialize, Serialize)]
pub struct Turn {
    pub role: Role,
    pub content: String,
}

pub struct NewSession {
    pub plugin: String,
    pub model_id: String,
    pub turns: Vec<Turn>,
    pub total_tokens: i64,
}

#[derive(Deserialize)]
pub struct Session {
    pub session_id: String,
    pub plugin: String,
    pub model_id: String,
    /// The turns as JSON text.
    turns: String,
    pub total_tokens: i64,
    pub updated_at: Timestamp,
}

impl Session {
    /// This module wrote the text, so it parses. One that somehow does not carries no
    /// conversation, and does not fail the chat of the player.
    pub fn turns(&self) -> Vec<Turn> {
        serde_json::from_str(&self.turns).unwrap_or_default()
    }
}

pub async fn find(db: &Db, id: &str) -> Result<Option<Session>, Error> {
    let query = sql("select session_id, plugin, model_id, turns, total_tokens, updated_at \
                     from mcagentschat_sessions where session_id = ?");
    db.fetch_optional(query.bind(id)).await
}

pub async fn save(db: &Db, id: &str, session: NewSession, at: Timestamp) -> Result<(), Error> {
    let turns = serde_json::to_string(&session.turns).map_err(|error| Error::Encode(error.into()))?;
    let row = insert("mcagentschat_sessions")
        .set("session_id", id)
        .set("plugin", session.plugin)
        .set("model_id", session.model_id)
        .set("turns", turns)
        .set("total_tokens", session.total_tokens)
        .set("updated_at", at)
        .or_update(&["session_id"], &["plugin", "model_id", "turns", "total_tokens", "updated_at"]);
    db.execute(row).await.map(drop)
}

pub async fn delete(db: &Db, id: &str) -> Result<(), Error> {
    db.execute(sql("delete from mcagentschat_sessions where session_id = ?").bind(id)).await.map(drop)
}
