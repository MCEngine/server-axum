//! Every statement behind MCEconomyMarket.

use serde::{Deserialize, Serialize};

use super::super::action::money;
use crate::db::{Db, Error, insert, sql};

#[derive(Deserialize, Serialize)]
pub struct MarketItem {
    pub market_name: String,
    pub item_index: i64,
    pub metadata: Option<String>,
    #[serde(serialize_with = "money")]
    pub buy_price: i64,
    #[serde(serialize_with = "money")]
    pub sell_price: i64,
    pub currency: String,
    pub amount: i64,
}

const ITEM: &str =
    "select market_name, item_index, metadata, buy_price, sell_price, currency, amount from market_items";

pub async fn save_item(db: &Db, item: MarketItem) -> Result<(), Error> {
    let row = insert("market_items")
        .set("market_name", item.market_name)
        .set("item_index", item.item_index)
        .set("metadata", item.metadata)
        .set("buy_price", item.buy_price)
        .set("sell_price", item.sell_price)
        .set("currency", item.currency)
        .set("amount", item.amount)
        .or_update(&["market_name", "item_index"], &["metadata", "buy_price", "sell_price", "currency", "amount"]);
    db.execute(row).await.map(drop)
}

pub async fn item(db: &Db, market: &str, index: i64) -> Result<Option<MarketItem>, Error> {
    db.fetch_optional(sql(ITEM).push(" where market_name = ? and item_index = ?").bind(market).bind(index)).await
}

pub async fn items(db: &Db, market: &str) -> Result<Vec<MarketItem>, Error> {
    db.fetch_all(sql(ITEM).push(" where market_name = ? order by item_index").bind(market)).await
}

pub async fn markets(db: &Db) -> Result<Vec<String>, Error> {
    #[derive(Deserialize)]
    struct Market {
        market_name: String,
    }
    let rows: Vec<Market> =
        db.fetch_all(sql("select distinct market_name from market_items order by market_name")).await?;
    Ok(rows.into_iter().map(|row| row.market_name).collect())
}

/// Whether there was such an item.
pub async fn delete_item(db: &Db, market: &str, index: i64) -> Result<bool, Error> {
    let delete = sql("delete from market_items where market_name = ? and item_index = ?").bind(market).bind(index);
    Ok(db.execute(delete).await? > 0)
}
