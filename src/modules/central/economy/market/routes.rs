//! The actions of `POST /api/economy/market`.

use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};

use super::super::action;
use super::repository::{self, MarketItem};
use crate::error::Result;
use crate::http::{Fields, JsonBody};
use crate::state::AppState;

const ACTIONS: &[&str] = &["save_item", "get_item", "get_items", "list_markets", "delete_item"];

pub async fn handle(State(app): State<AppState>, body: JsonBody) -> Result<Json<Value>> {
    let db = &app.db;
    let answer = match action::named(&body) {
        "save_item" => {
            repository::save_item(db, new_item(body.fields())?).await?;
            json!({ "success": true })
        }
        "get_item" => {
            let (market, index) = item_key(body.fields())?;
            json!({ "item": repository::item(db, &market, index).await? })
        }
        "get_items" => {
            let mut fields = body.fields();
            let market = market_name(&mut fields);
            fields.finish()?;
            json!({ "items": repository::items(db, &market).await? })
        }
        "list_markets" => json!({ "markets": repository::markets(db).await? }),
        "delete_item" => {
            let (market, index) = item_key(body.fields())?;
            json!({ "success": repository::delete_item(db, &market, index).await? })
        }
        _ => return Err(action::unknown(&body, ACTIONS)),
    };
    Ok(Json(answer))
}

fn market_name(fields: &mut Fields<'_>) -> String {
    fields.text("market_name").min(1).max(255).required()
}

fn item_key(mut fields: Fields<'_>) -> Result<(String, i64)> {
    let key = (market_name(&mut fields), fields.int("item_index").required());
    fields.finish()?;
    Ok(key)
}

fn new_item(mut fields: Fields<'_>) -> Result<MarketItem> {
    let item = MarketItem {
        market_name: market_name(&mut fields),
        item_index: fields.int("item_index").required(),
        metadata: fields.text("metadata").nullish(),
        buy_price: fields.whole_number("buy_price").required(),
        sell_price: fields.whole_number("sell_price").required(),
        currency: fields.text("currency").min(1).max(64).required(),
        amount: fields.int("amount").required(),
    };
    fields.finish()?;
    Ok(item)
}
