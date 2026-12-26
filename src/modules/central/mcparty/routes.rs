//! `/api/mcparty`. A change answers `{outcome}` with 200, also when a rule refused it.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use serde_json::{Value, json};

use super::repository::{self, Filter, Member, Outcome};
use crate::error::{Error, Result};
use crate::http::{Fields, JsonBody, Params, Query, Validated};
use crate::modules::central::http::{uuid, uuid_param};
use crate::modules::central::universe::{MAX_NAME, is_name};
use crate::state::AppState;

const MAX_PLAYER_NAME: usize = 64;
const MAX_MEMBERS: i64 = 1000;
const MAX_HEIRS: usize = 5000;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/parties", get(find).post(create))
        .route("/parties/{party}", delete(disband))
        .route("/parties/{party}/name", put(rename))
        .route("/parties/{party}/leader", put(transfer))
        .route("/parties/{party}/members/{player}", put(join).delete(leave))
        .route("/players/{player}", put(rename_player))
        .route("/returns", post(returns))
        .route("/returns/{party}", delete(finish_return))
}

type Answer = Result<Json<Value>>;

fn answer(outcome: Outcome) -> Answer {
    Ok(Json(json!({ "outcome": outcome })))
}

fn party_name(field: Validated<'_, String>) -> String {
    let rule = "Not a name: 1 to 32 characters, a-z, 0-9 and single - between them.";
    field.check(|name| is_name("party", name), rule).required()
}

fn player_name(fields: &mut Fields<'_>) -> String {
    fields.text("name").min(1).max(MAX_PLAYER_NAME).required()
}

async fn find(State(app): State<AppState>, query: Query) -> Answer {
    let mut fields = query.fields();
    let player = uuid(fields.text("player")).optional();
    let name = fields.text("name").max(MAX_NAME).optional();
    let part = fields.text("search").max(MAX_NAME).default(String::new());
    let limit = fields.query_int("limit").min(1).max(100).default(100);
    fields.strict();
    fields.finish()?;
    let filter = match (player, name) {
        (Some(player), _) => Filter::Player(player),
        (None, Some(name)) => Filter::Name(name),
        (None, None) => Filter::Part(part, limit),
    };
    Ok(Json(json!({ "parties": repository::find(&app.db, filter).await? })))
}

async fn create(State(app): State<AppState>, body: JsonBody) -> Answer {
    let mut fields = body.fields();
    let id = uuid(fields.text("id")).required();
    let name = party_name(fields.text("name"));
    let leader = fields
        .field("leader")
        .object(|leader| Member { player: uuid(leader.text("player")).required(), name: player_name(leader) })
        .map(None, Some)
        .required();
    fields.strict();
    fields.finish()?;
    let leader = leader.ok_or_else(|| Error::bad_request("invalid_leader", "leader is missing."))?;
    answer(repository::create(&app.db, &id, &name, leader, app.now()).await?)
}

async fn rename(State(app): State<AppState>, Params(party): Params<String>, body: JsonBody) -> Answer {
    let party = uuid_param("party", &party)?;
    let mut fields = body.fields();
    let leader = uuid(fields.text("leader")).required();
    let name = party_name(fields.text("name"));
    fields.strict();
    fields.finish()?;
    answer(repository::rename(&app.db, &party, &leader, &name).await?)
}

async fn transfer(State(app): State<AppState>, Params(party): Params<String>, body: JsonBody) -> Answer {
    let party = uuid_param("party", &party)?;
    let mut fields = body.fields();
    let leader = uuid(fields.text("leader")).required();
    let member = uuid(fields.text("member")).required();
    fields.strict();
    fields.finish()?;
    answer(repository::transfer(&app.db, &party, &leader, &member).await?)
}

async fn join(
    State(app): State<AppState>,
    Params((party, player)): Params<(String, String)>,
    body: JsonBody,
) -> Answer {
    let (party, player) = (uuid_param("party", &party)?, uuid_param("player", &player)?);
    let mut fields = body.fields();
    let name = player_name(&mut fields);
    let max_members = fields.int("maxMembers").min(1).max(MAX_MEMBERS).required();
    fields.strict();
    fields.finish()?;
    answer(repository::join(&app.db, &party, Member { player, name }, max_members, app.now()).await?)
}

async fn leave(State(app): State<AppState>, Params((party, player)): Params<(String, String)>) -> Answer {
    let (party, player) = (uuid_param("party", &party)?, uuid_param("player", &player)?);
    answer(repository::leave(&app.db, &party, &player).await?)
}

async fn disband(State(app): State<AppState>, Params(party): Params<String>, body: JsonBody) -> Answer {
    let party = uuid_param("party", &party)?;
    let mut fields = body.fields();
    let leader = uuid(fields.text("leader")).required();
    fields.strict();
    fields.finish()?;
    answer(repository::disband(&app.db, &party, &leader, app.now()).await?)
}

async fn rename_player(
    State(app): State<AppState>,
    Params(player): Params<String>,
    body: JsonBody,
) -> Result<StatusCode> {
    let player = uuid_param("player", &player)?;
    let mut fields = body.fields();
    let name = player_name(&mut fields);
    fields.strict();
    fields.finish()?;
    repository::rename_player(&app.db, &player, &name).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The disbanded parties whose items wait for one of these players.
async fn returns(State(app): State<AppState>, body: JsonBody) -> Answer {
    let mut fields = body.fields();
    let heirs = fields.field("heirs").list().each(|heir| uuid(heir.text()).required()).required();
    if heirs.len() > MAX_HEIRS {
        fields.issue("heirs", format!("At most {MAX_HEIRS}."));
    }
    fields.finish()?;
    let returns: Value = repository::returns(&app.db, heirs)
        .await?
        .iter()
        .map(|row| json!({ "party": row.party_id, "heir": row.heir }))
        .collect();
    Ok(Json(json!({ "returns": returns })))
}

async fn finish_return(State(app): State<AppState>, Params(party): Params<String>) -> Result<StatusCode> {
    repository::finish_return(&app.db, &uuid_param("party", &party)?).await?;
    Ok(StatusCode::NO_CONTENT)
}
