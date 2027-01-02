//! `/api/mcstory/stories`, `/api/mcstory/achievements`, and `/api/mcstory/accounts/{accountType}/{accountUuid}`.

use std::sync::LazyLock;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, put};
use axum::{Json, Router};
use regex::Regex;
use serde_json::{Value, json};

use super::repository::{self, NewAchievement, NewStory, Story};
use crate::error::{Error, Result};
use crate::http::{Fields, JsonBody, Params, Query};
use crate::modules::central::http::{AccountKey, account_type, uuid, uuid_param};
use crate::state::AppState;

/// An achievement key as MCStory writes it, in snake case.
static ACHIEVEMENT_KEY: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[a-z0-9][a-z0-9_]{0,63}$").expect("a pattern"));

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/stories", get(newest).post(add))
        .route("/stories/{id}", get(read).put(edit).delete(remove_story))
        .route("/achievements/{key}", put(retitle).delete(remove_achievement))
        .route("/accounts/{account_type}/{account_uuid}/stories", get(newest_of_account))
        .route("/accounts/{account_type}/{account_uuid}/achievements", get(achievements))
        .route("/accounts/{account_type}/{account_uuid}/achievements/{key}", put(award))
}

fn title(fields: &mut Fields<'_>) -> String {
    fields.text("title").trim().min(1).max(200).required()
}

fn source(fields: &mut Fields<'_>) -> String {
    fields.text("source").trim().min(1).max(100).required()
}

fn story(fields: &mut Fields<'_>) -> NewStory {
    let story = NewStory {
        title: title(fields),
        content: fields.text("content").trim().min(1).max(20_000).required(),
        account_type: account_type(fields.text("account_type")).nullish(),
        account_uuid: uuid(fields.text("account_uuid")).nullish(),
        source: source(fields),
    };
    if fields.is_valid() && story.account_type.is_some() != story.account_uuid.is_some() {
        fields.issue("account_uuid", "account_type and account_uuid are given together or not at all.");
    }
    story
}

fn limit(query: &Query) -> Result<i64> {
    let mut fields = query.fields();
    let limit = fields.query_int("limit").min(1).max(100).default(10);
    fields.finish()?;
    Ok(limit)
}

async fn add(State(app): State<AppState>, body: JsonBody) -> Result<(StatusCode, Json<Value>)> {
    let mut fields = body.fields();
    let id = uuid(fields.text("id")).required();
    let story = story(&mut fields);
    fields.finish()?;
    let now = app.now();
    if !repository::add_story(&app.db, &id, &story, now).await? {
        return Err(Error::conflict("story_exists", "A story with this id is already archived."));
    }
    let view = json!({
        "id": id,
        "title": story.title,
        "content": story.content,
        "account_type": story.account_type,
        "account_uuid": story.account_uuid,
        "source": story.source,
        "created_at": now,
    });
    Ok((StatusCode::CREATED, Json(json!({ "story": view }))))
}

async fn newest(State(app): State<AppState>, query: Query) -> Result<Json<Value>> {
    let limit = limit(&query)?;
    Ok(Json(json!({ "stories": repository::newest_stories(&app.db, None, limit).await? })))
}

async fn newest_of_account(State(app): State<AppState>, account: AccountKey, query: Query) -> Result<Json<Value>> {
    let limit = limit(&query)?;
    Ok(Json(json!({ "stories": repository::newest_stories(&app.db, Some(&account), limit).await? })))
}

async fn read(State(app): State<AppState>, Params(id): Params<String>) -> Result<Json<Value>> {
    let story = find(&app, &uuid_param("id", &id)?).await?;
    Ok(Json(json!({ "story": story })))
}

async fn edit(State(app): State<AppState>, Params(id): Params<String>, body: JsonBody) -> Result<Json<Value>> {
    let id = uuid_param("id", &id)?;
    let mut fields = body.fields();
    let edit = story(&mut fields);
    fields.finish()?;
    repository::edit_story(&app.db, &id, edit).await?;
    let story = find(&app, &id).await?;
    Ok(Json(json!({ "story": story })))
}

async fn find(app: &AppState, id: &str) -> Result<Story> {
    let story = repository::story(&app.db, id).await?;
    story.ok_or_else(|| Error::not_found("story_not_found", "No story with this id is archived."))
}

/// Awards an achievement once. A repeat answers the first award.
async fn award(
    State(app): State<AppState>,
    Params((account_type, account_uuid, key)): Params<(String, String, String)>,
    body: JsonBody,
) -> Result<(StatusCode, Json<Value>)> {
    let account = AccountKey::from_path(&account_type, &account_uuid)?;
    check_key(&key)?;
    let mut fields = body.fields();
    let new = NewAchievement {
        title: title(&mut fields),
        description: fields.text("description").trim().min(1).max(2000).required(),
        source: source(&mut fields),
    };
    fields.finish()?;

    let awarded = repository::award(&app.db, &account, &key, &new, app.now()).await?;
    let held = repository::achievement(&app.db, &account, &key).await?;
    let status = if awarded { StatusCode::CREATED } else { StatusCode::OK };
    Ok((status, Json(json!({ "awarded": awarded, "achievement": held }))))
}

fn check_key(key: &str) -> Result<()> {
    if !ACHIEVEMENT_KEY.is_match(key) {
        return Err(Error::bad_request("invalid_achievement_key", "key is not an achievement key."));
    }
    Ok(())
}

fn no_achievement() -> Error {
    Error::not_found("achievement_not_found", "No achievement has this key.")
}

async fn remove_story(State(app): State<AppState>, Params(id): Params<String>) -> Result<StatusCode> {
    if !repository::delete_story(&app.db, &uuid_param("id", &id)?).await? {
        return Err(Error::not_found("story_not_found", "No story with this id is archived."));
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn remove_achievement(State(app): State<AppState>, Params(key): Params<String>) -> Result<StatusCode> {
    check_key(&key)?;
    if !repository::delete_achievement(&app.db, &key).await? {
        return Err(no_achievement());
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn retitle(State(app): State<AppState>, Params(key): Params<String>, body: JsonBody) -> Result<StatusCode> {
    check_key(&key)?;
    let mut fields = body.fields();
    let title = title(&mut fields);
    let description = fields.text("description").trim().min(1).max(2000).optional();
    fields.finish()?;
    if !repository::retitle_achievement(&app.db, &key, &title, description.as_deref()).await? {
        return Err(no_achievement());
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn achievements(State(app): State<AppState>, account: AccountKey) -> Result<Json<Value>> {
    Ok(Json(json!({ "achievements": repository::achievements(&app.db, &account).await? })))
}
