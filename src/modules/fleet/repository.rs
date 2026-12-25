//! Every statement of the fleet module.

use serde::Deserialize;

use crate::db::{Db, Error, insert, sql, update};
use crate::util::clock::Timestamp;

/// A registered server. Its key is not here: it is shown once and never read again.
#[derive(Clone, Debug, Deserialize)]
pub struct ServerRecord {
    pub id: String,
    pub owner_account_id: String,
    pub server_url: Option<String>,
    pub name: String,
    pub platform: Option<String>,
    pub mc_version: Option<String>,
    pub agent_version: Option<String>,
    pub last_seen_at: Option<Timestamp>,
    pub created_at: Timestamp,
}

/// A plugin on a server, or one that should be there.
#[derive(Clone, Debug, Deserialize)]
pub struct InstalledPlugin {
    pub plugin_id: String,
    pub product_id: Option<String>,
    pub installed_version: Option<String>,
    pub installed_sha256: Option<String>,
    pub desired_version: Option<String>,
    pub state: String,
    pub last_error: Option<String>,
}

/// A change: nothing leaves a value alone, and `server_url: Some(None)` clears it.
#[derive(Default)]
pub struct ServerPatch {
    pub name: Option<String>,
    pub server_url: Option<Option<String>>,
    pub platform: Option<&'static str>,
    pub mc_version: Option<String>,
    pub agent_version: Option<String>,
    pub last_seen_at: Option<Timestamp>,
}

pub struct NewServer<'a> {
    pub id: &'a str,
    pub owner_account_id: &'a str,
    pub server_key: &'a str,
    pub name: String,
    pub server_url: Option<String>,
}

const SERVER: &str = "select id, owner_account_id, server_url, name, platform, mc_version, agent_version, \
    last_seen_at, created_at from minecraft_servers";
const PLUGIN: &str = "select plugin_id, product_id, installed_version, installed_sha256, desired_version, state, \
    last_error from server_plugins";

pub async fn insert_server(db: &Db, new: NewServer<'_>, at: Timestamp) -> Result<(), Error> {
    let row = insert("minecraft_servers")
        .set("id", new.id)
        .set("owner_account_id", new.owner_account_id)
        .set("server_key", new.server_key)
        .set("name", new.name)
        .set("server_url", new.server_url)
        .set("created_at", at)
        .set("updated_at", at);
    db.execute(row).await.map(drop)
}

pub async fn find_server(db: &Db, id: &str) -> Result<Option<ServerRecord>, Error> {
    db.fetch_optional(sql(SERVER).push(" where id = ?").bind(id)).await
}

/// The servers of an account, the oldest first.
pub async fn list_servers(db: &Db, owner_account_id: &str) -> Result<Vec<ServerRecord>, Error> {
    db.fetch_all(sql(SERVER).push(" where owner_account_id = ? order by created_at, id").bind(owner_account_id)).await
}

/// A server of this account with this address. Two accounts may use the same one.
pub async fn find_server_by_url(db: &Db, owner_account_id: &str, url: &str) -> Result<Option<ServerRecord>, Error> {
    let query = sql(SERVER).push(" where owner_account_id = ? and server_url = ?");
    db.fetch_optional(query.bind(owner_account_id).bind(url)).await
}

/// Changes a server, and says whether it was there. In a transaction, every other change
/// of this server and its plugins then waits for the end of it.
pub async fn change_server(db: &Db, id: &str, patch: ServerPatch, at: Timestamp) -> Result<bool, Error> {
    let change = update("minecraft_servers", sql("id = ?").bind(id))
        .set_some("name", patch.name)
        .set_some("server_url", patch.server_url)
        .set_some("platform", patch.platform)
        .set_some("mc_version", patch.mc_version)
        .set_some("agent_version", patch.agent_version)
        .set_some("last_seen_at", patch.last_seen_at)
        .set("updated_at", at);
    Ok(db.execute(change).await? > 0)
}

/// Deletes a server with everything of it. Run it in a transaction.
pub async fn delete_server(db: &Db, id: &str) -> Result<(), Error> {
    // MySQL 8 does not cascade.
    for table in ["server_plugins", "fleet_events"] {
        db.execute(sql(format!("delete from {table} where server_id = ?")).bind(id)).await?;
    }
    // A mirrored file is still in the storage, and its row is what deletes it there.
    let mirrors = update("external_sources", sql("server_id = ?").bind(id));
    db.execute(mirrors.set("server_id", None::<&str>)).await?;
    db.execute(sql("delete from minecraft_servers where id = ?").bind(id)).await.map(drop)
}

pub async fn list_plugins(db: &Db, server_id: &str) -> Result<Vec<InstalledPlugin>, Error> {
    db.fetch_all(sql(PLUGIN).push(" where server_id = ? order by plugin_id").bind(server_id)).await
}

pub async fn find_plugin(db: &Db, server_id: &str, plugin_id: &str) -> Result<Option<InstalledPlugin>, Error> {
    db.fetch_optional(sql(PLUGIN).push(" where server_id = ? and plugin_id = ?").bind(server_id).bind(plugin_id)).await
}

pub async fn delete_plugins(db: &Db, server_id: &str) -> Result<(), Error> {
    db.execute(sql("delete from server_plugins where server_id = ?").bind(server_id)).await.map(drop)
}

/// Writes a plugin of a server, over the row it already has.
pub async fn save_plugin(db: &Db, server_id: &str, plugin: &InstalledPlugin, at: Timestamp) -> Result<(), Error> {
    let row = insert("server_plugins")
        .set("server_id", server_id)
        .set("plugin_id", &plugin.plugin_id)
        .set("product_id", plugin.product_id.as_deref())
        .set("installed_version", plugin.installed_version.as_deref())
        .set("installed_sha256", plugin.installed_sha256.as_deref())
        .set("desired_version", plugin.desired_version.as_deref())
        .set("state", &plugin.state)
        .set("last_error", plugin.last_error.as_deref())
        .set("created_at", at)
        .set("updated_at", at)
        .or_update(
            &["server_id", "plugin_id"],
            &[
                "product_id",
                "installed_version",
                "installed_sha256",
                "desired_version",
                "state",
                "last_error",
                "updated_at",
            ],
        );
    db.execute(row).await.map(drop)
}

/// Says whether the plugin was there.
pub async fn mark_for_deletion(db: &Db, server_id: &str, plugin_id: &str, at: Timestamp) -> Result<bool, Error> {
    let plugin = sql("server_id = ? and plugin_id = ?").bind(server_id).bind(plugin_id);
    let change = update("server_plugins", plugin).set("state", "pending_delete").set("desired_version", None::<String>);
    Ok(db.execute(change.set("updated_at", at)).await? > 0)
}

/// Removes a plugin that waited for its deletion, and says whether there was one.
pub async fn delete_marked_plugin(db: &Db, server_id: &str, plugin_id: &str) -> Result<bool, Error> {
    let query = sql("delete from server_plugins where server_id = ? and plugin_id = ? and state = 'pending_delete'");
    Ok(db.execute(query.bind(server_id).bind(plugin_id)).await? > 0)
}

pub async fn set_state(
    db: &Db,
    server_id: &str,
    plugin_id: &str,
    state: &str,
    error: Option<&str>,
    at: Timestamp,
) -> Result<(), Error> {
    let plugin = sql("server_id = ? and plugin_id = ?").bind(server_id).bind(plugin_id);
    let change = update("server_plugins", plugin).set("state", state).set("last_error", error);
    db.execute(change.set("updated_at", at)).await.map(drop)
}
