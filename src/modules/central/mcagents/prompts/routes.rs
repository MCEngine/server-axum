//! `/api/mcagents/prompts`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, put};
use axum::{Json, Router};

use super::super::owner;
use super::repository::{self, Prompt};
use crate::error::{Error, Result};
use crate::http::{Fields, JsonBody, Query};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/prompts", get(list).post(save).put(change).delete(remove))
        .route("/prompts/find", get(find))
        .route("/prompts/tools", put(set_tools))
}

fn no_such_prompt() -> Error {
    Error::not_found("prompt_not_found", "No such saved prompt.")
}

fn prompt_id(fields: &mut Fields<'_>) -> String {
    fields.text("prompt_id").trim().min(1).max(128).required()
}

/// Saves a prompt unless there is one of that id, and answers the stored one.
async fn save(State(app): State<AppState>, body: JsonBody) -> Result<Json<Prompt>> {
    let mut fields = body.fields();
    let owner = owner(&mut fields);
    let id = prompt_id(&mut fields);
    let prompt = fields.text("prompt").min(1).required();
    let tools = fields.text("tools").default(String::new());
    fields.finish()?;
    Ok(Json(repository::ensure(&app.db, &owner, &id, &prompt, &tools, app.now()).await?))
}

async fn find(State(app): State<AppState>, query: Query) -> Result<Json<Prompt>> {
    let mut fields = query.fields();
    let owner = owner(&mut fields);
    let id = prompt_id(&mut fields);
    fields.finish()?;
    Ok(Json(repository::find(&app.db, &owner, &id).await?.ok_or_else(no_such_prompt)?))
}

async fn list(State(app): State<AppState>, query: Query) -> Result<Json<Vec<Prompt>>> {
    let mut fields = query.fields();
    let owner = owner(&mut fields);
    fields.finish()?;
    Ok(Json(repository::list(&app.db, &owner).await?))
}

async fn set_tools(State(app): State<AppState>, body: JsonBody) -> Result<Json<Prompt>> {
    let mut fields = body.fields();
    let owner = owner(&mut fields);
    let id = prompt_id(&mut fields);
    let tools = fields.text("tools").default(String::new());
    fields.finish()?;
    repository::set_tools(&app.db, &owner, &id, &tools, app.now()).await?;
    Ok(Json(repository::find(&app.db, &owner, &id).await?.ok_or_else(no_such_prompt)?))
}

/// Replaces the text and the tools of a prompt.
async fn change(State(app): State<AppState>, body: JsonBody) -> Result<Json<Prompt>> {
    let mut fields = body.fields();
    let owner = owner(&mut fields);
    let id = prompt_id(&mut fields);
    let prompt = fields.text("prompt").min(1).required();
    let tools = fields.text("tools").default(String::new());
    fields.finish()?;
    repository::change(&app.db, &owner, &id, &prompt, &tools, app.now()).await?;
    Ok(Json(repository::find(&app.db, &owner, &id).await?.ok_or_else(no_such_prompt)?))
}

async fn remove(State(app): State<AppState>, query: Query) -> Result<StatusCode> {
    let mut fields = query.fields();
    let owner = owner(&mut fields);
    let id = prompt_id(&mut fields);
    fields.finish()?;
    repository::delete(&app.db, &owner, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}
