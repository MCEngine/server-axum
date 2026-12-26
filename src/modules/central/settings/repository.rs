//! Every statement about plugin settings.

use serde::{Deserialize, Serialize};

use crate::db::{Db, Error, insert, sql};
use crate::util::clock::Timestamp;

#[derive(Deserialize, Serialize)]
pub struct Setting {
    pub setting: String,
    /// JSON text, which only MCLibs reads.
    pub value: String,
}

pub async fn all(db: &Db, plugin: &str) -> Result<Vec<Setting>, Error> {
    db.fetch_all(sql("select setting, value from plugin_settings where plugin = ? order by setting").bind(plugin)).await
}

/// Saves a setting in place of itself and everything below its path.
pub async fn put(db: &Db, plugin: &str, row: Setting, at: Timestamp) -> Result<(), Error> {
    let tx = db.begin().await?;
    delete(&tx, plugin, &row.setting).await?;
    let row = insert("plugin_settings")
        .set("plugin", plugin)
        .set("setting", row.setting)
        .set("value", row.value)
        .set("updated_at", at)
        .or_update(&["plugin", "setting"], &["value", "updated_at"]);
    tx.execute(row).await?;
    tx.commit().await
}

/// Forgets a setting and everything below its path.
pub async fn delete(db: &Db, plugin: &str, setting: &str) -> Result<(), Error> {
    let below = setting.replace('!', "!!").replace('%', "!%").replace('_', "!_");
    let rows = sql("delete from plugin_settings where plugin = ? and (setting = ? or setting like ? escape '!')");
    db.execute(rows.bind(plugin).bind(setting).bind(format!("{below}.%"))).await.map(drop)
}
