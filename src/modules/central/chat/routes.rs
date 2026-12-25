//! `/api/mcagents-chat/sessions/{id}`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};

use super::repository::{self, NewSession, Role, Turn};
use crate::error::{Error, Result};
use crate::http::{Fields, JsonBody, Params};
use crate::modules::central::http::uuid_param;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/sessions/{id}", get(read).put(save).delete(remove))
}

async fn read(State(app): State<AppState>, Params(id): Params<String>) -> Result<Json<Value>> {
    let session = repository::find(&app.db, &uuid_param("id", &id)?)
        .await?
        .ok_or_else(|| Error::not_found("session_not_found", "No open chat session."))?;
    Ok(Json(json!({
        "session_id": session.session_id,
        "plugin": session.plugin,
        "model_id": session.model_id,
        "turns": session.turns(),
        "total_tokens": session.total_tokens,
        "updated_at": session.updated_at,
    })))
}

fn turn(fields: &mut Fields<'_>) -> Turn {
    let role = fields.choice("role", &["user", "assistant"]).required();
    Turn {
        role: if role == "assistant" { Role::Assistant } else { Role::User },
        content: fields.text("content").required(),
    }
}

async fn save(State(app): State<AppState>, Params(id): Params<String>, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let session = NewSession {
        plugin: fields.text("plugin").min(1).max(64).required(),
        model_id: fields.text("model_id").max(255).default(String::new()),
        turns: fields.field("turns").list().max(2000).each(|item| item.object(turn).required()).default(Vec::new()),
        total_tokens: fields.int("total_tokens").min(0).default(0),
    };
    fields.finish()?;
    repository::save(&app.db, &uuid_param("id", &id)?, session, app.now()).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove(State(app): State<AppState>, Params(id): Params<String>) -> Result<StatusCode> {
    repository::delete(&app.db, &uuid_param("id", &id)?).await?;
    Ok(StatusCode::NO_CONTENT)
}
