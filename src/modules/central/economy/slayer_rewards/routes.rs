//! The actions of `POST /api/economy/slayerrewards`.

use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};

use super::super::action;
use super::repository::{self, NewKill, Reward};
use crate::error::Result;
use crate::http::{Fields, JsonBody};
use crate::modules::central::http::uuid;
use crate::state::AppState;
use crate::util::clock::Timestamp;

const ACTIONS: &[&str] = &["log_kill", "log_reward", "get_kills", "get_rewards"];

pub async fn handle(State(app): State<AppState>, body: JsonBody) -> Result<Json<Value>> {
    let db = &app.db;
    let answer = match action::named(&body) {
        "log_kill" => {
            repository::log_kill(db, new_kill(body.fields())?, app.now()).await?;
            json!({ "success": true })
        }
        "log_reward" => {
            repository::log_reward(db, new_reward(body.fields(), app.now())?).await?;
            json!({ "success": true })
        }
        "get_kills" => {
            let (player, limit) = page(body.fields())?;
            json!({ "kills": repository::kills(db, &player, limit).await? })
        }
        "get_rewards" => {
            let (player, limit) = page(body.fields())?;
            json!({ "rewards": repository::rewards(db, &player, limit).await? })
        }
        _ => return Err(action::unknown(&body, ACTIONS)),
    };
    Ok(Json(answer))
}

fn player_uuid(fields: &mut Fields<'_>) -> String {
    uuid(fields.text("player_uuid")).required()
}

fn code(fields: &mut Fields<'_>, name: &str) -> String {
    fields.text(name).min(1).max(64).required()
}

fn new_kill(mut fields: Fields<'_>) -> Result<NewKill> {
    let kill = NewKill {
        player_uuid: player_uuid(&mut fields),
        mob_type: code(&mut fields, "mob_type"),
        world: fields.text("world").max(255).nullish(),
        x: fields.number("x").default(0.0),
        y: fields.number("y").default(0.0),
        z: fields.number("z").default(0.0),
    };
    fields.finish()?;
    Ok(kill)
}

fn new_reward(mut fields: Fields<'_>, created_at: Timestamp) -> Result<Reward> {
    let reward = Reward {
        player_uuid: player_uuid(&mut fields),
        mob_type: code(&mut fields, "mob_type"),
        currency: code(&mut fields, "currency"),
        amount: fields.whole_number("amount").required(),
        created_at,
    };
    fields.finish()?;
    Ok(reward)
}

fn page(mut fields: Fields<'_>) -> Result<(String, i64)> {
    let page = (player_uuid(&mut fields), fields.int("limit").min(1).max(1000).default(50));
    fields.finish()?;
    Ok(page)
}
