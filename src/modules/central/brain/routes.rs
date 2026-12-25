//! `/api/mcagents/ask_global` and `/api/mcagents/knowledge`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{delete, get, post};
use axum::{Extension, Json, Router};
use serde_json::{Value, json};

use super::repository::{self, NewPage, Page};
use super::service::{Answer, BrainService, Question};
use crate::error::{Error, Result};
use crate::http::{Fields, JsonBody, Params, Query};
use crate::modules::central::http::int_param;
use crate::modules::central::keys::{CentralCaller, CentralScope, grants};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/ask_global", post(ask))
        .route("/knowledge", get(newest).post(add))
        .route("/knowledge/{id}", delete(remove))
}

/// The key of the caller for the AI API. Spent on this request, never stored.
fn token(fields: &mut Fields<'_>) -> String {
    fields.text("token").trim().min(1).max(512).required()
}

fn api_url(fields: &mut Fields<'_>) -> Option<String> {
    fields.text("api_url").url().max(2048).optional()
}

async fn ask(
    State(brain): State<BrainService>,
    Extension(caller): Extension<CentralCaller>,
    body: JsonBody,
) -> Result<Json<Answer>> {
    let mut fields = body.fields();
    let question = Question {
        question: fields.text("question").trim().min(1).max(20_000).required(),
        token: token(&mut fields),
        model: fields.text("model").trim().min(1).max(255).optional(),
        api_url: api_url(&mut fields),
        // The log is a family of its own, so a key without its scope does not read it here.
        include_logs: fields.boolean("include_logs").default(false) && grants(&caller.scopes, CentralScope::Mclog),
    };
    fields.finish()?;
    Ok(Json(brain.ask(question).await?))
}

async fn add(State(brain): State<BrainService>, body: JsonBody) -> Result<(StatusCode, Json<Page>)> {
    let mut fields = body.fields();
    let new = NewPage {
        title: fields.text("title").trim().min(1).max(255).required(),
        content: fields.text("content").min(1).max(100_000).required(),
        source: fields.text("source").max(2048).nullish(),
    };
    let (token, api_url) = (token(&mut fields), api_url(&mut fields));
    fields.finish()?;
    Ok((StatusCode::CREATED, Json(brain.add_page(new, token, api_url).await?)))
}

async fn newest(State(app): State<AppState>, query: Query) -> Result<Json<Value>> {
    let mut fields = query.fields();
    let limit = fields.query_int("limit").min(1).max(500).default(50);
    fields.finish()?;
    Ok(Json(json!({ "knowledge": repository::newest(&app.db, limit).await? })))
}

async fn remove(State(app): State<AppState>, Params(id): Params<String>) -> Result<StatusCode> {
    if repository::remove(&app.db, int_param("id", &id)?).await? {
        return Ok(StatusCode::NO_CONTENT);
    }
    Err(Error::not_found("knowledge_not_found", "No such knowledge page."))
}
