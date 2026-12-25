//! Which servers there are, what they report, and what they have to do next.

use std::collections::{HashMap, HashSet};

use axum::extract::FromRef;
use serde_json::{Value, json};

use super::repository::{self, InstalledPlugin, NewServer, ServerPatch, ServerRecord};
use crate::db::Tx;
use crate::error::{Error, Result};
use crate::modules::product::ProductService;
use crate::state::AppState;
use crate::util::clock::Timestamp;
use crate::util::ids::ulid;
use crate::util::version::is_newer_than;

/// How long a plugin waits before it asks again. The server decides it, or a busy one
/// could not slow its fleet down.
const POLL_SECONDS: u32 = 300;

const INSTALLED: &str = "installed";
const PENDING_UPDATE: &str = "pending_update";
const PENDING_DELETE: &str = "pending_delete";

#[derive(Clone)]
pub struct FleetService {
    app: AppState,
    products: ProductService,
}

impl FromRef<AppState> for FleetService {
    fn from_ref(app: &AppState) -> Self {
        Self { app: app.clone(), products: ProductService::from_ref(app) }
    }
}

/// One plugin as a server reports it.
pub struct ReportedPlugin {
    pub plugin_id: String,
    pub version: Option<String>,
    pub sha256: Option<String>,
    pub product_id: Option<String>,
}

fn no_such_server() -> Error {
    Error::not_found("server_not_found", "No such server.")
}

/// Whether a plugin runs what it should: nobody asked for a version, or it has that one.
fn state_of(desired: Option<&str>, installed: Option<&str>) -> &'static str {
    if desired.is_none() || desired == installed { INSTALLED } else { PENDING_UPDATE }
}

/// What the server has after a report. What somebody asked for in the panel stays: it is
/// not the server's to overwrite.
fn merged(reported: ReportedPlugin, before: Option<&InstalledPlugin>) -> InstalledPlugin {
    let desired = before.and_then(|before| before.desired_version.clone());
    let state = match before {
        Some(before) if before.state == PENDING_DELETE => PENDING_DELETE,
        _ => state_of(desired.as_deref(), reported.version.as_deref()),
    };
    InstalledPlugin {
        plugin_id: reported.plugin_id,
        product_id: reported.product_id.or_else(|| before.and_then(|before| before.product_id.clone())),
        installed_version: reported.version,
        installed_sha256: reported.sha256,
        desired_version: desired,
        state: state.to_owned(),
        last_error: None,
    }
}

impl FleetService {
    /// Registers a server and answers its key, which is shown this once. The key and not
    /// the address is its identity: an address changes, and two people may share one.
    pub async fn register(
        &self,
        owner_id: &str,
        name: String,
        server_url: Option<String>,
    ) -> Result<(ServerRecord, String)> {
        let (id, server_key) = (ulid(), ulid());
        self.assert_url_free(owner_id, server_url.as_deref(), &id).await?;
        let new = NewServer { id: &id, owner_account_id: owner_id, server_key: &server_key, name, server_url };
        repository::insert_server(&self.app.db, new, self.app.now()).await?;
        Ok((self.require_server(&id, owner_id).await?, server_key))
    }

    /// A server of this account. One of somebody else is missing, so that nobody can look
    /// for the servers of others.
    pub async fn require_server(&self, id: &str, owner_id: &str) -> Result<ServerRecord> {
        let server = repository::find_server(&self.app.db, id).await?;
        server.filter(|server| server.owner_account_id == owner_id).ok_or_else(no_such_server)
    }

    pub async fn list_servers(&self, owner_id: &str) -> Result<Vec<ServerRecord>> {
        Ok(repository::list_servers(&self.app.db, owner_id).await?)
    }

    pub async fn change_server(&self, id: &str, owner_id: &str, patch: ServerPatch) -> Result<ServerRecord> {
        self.require_server(id, owner_id).await?;
        self.assert_url_free(owner_id, patch.server_url.as_ref().and_then(Option::as_deref), id).await?;
        repository::change_server(&self.app.db, id, patch, self.app.now()).await?;
        self.require_server(id, owner_id).await
    }

    pub async fn remove_server(&self, id: &str, owner_id: &str) -> Result<()> {
        self.require_server(id, owner_id).await?;
        let tx = self.app.db.begin().await?;
        repository::delete_server(&tx, id).await?;
        Ok(tx.commit().await?)
    }

    async fn assert_url_free(&self, owner_id: &str, url: Option<&str>, server_id: &str) -> Result<()> {
        let Some(url) = url else { return Ok(()) };
        let holder = repository::find_server_by_url(&self.app.db, owner_id, url).await?;
        if holder.is_some_and(|holder| holder.id != server_id) {
            return Err(Error::conflict("server_url_taken", "Another of your servers already uses that URL."));
        }
        Ok(())
    }

    pub async fn list_plugins(&self, server_id: &str) -> Result<Vec<InstalledPlugin>> {
        Ok(repository::list_plugins(&self.app.db, server_id).await?)
    }

    /// Replaces everything a server has with its report. A plugin somebody removed by hand
    /// is not in it, and would stay here for ever otherwise.
    pub async fn report_inventory(
        &self,
        server_id: &str,
        facts: ServerPatch,
        plugins: Vec<ReportedPlugin>,
    ) -> Result<()> {
        self.products.assert_known(plugins.iter().filter_map(|plugin| plugin.product_id.as_deref()).collect()).await?;
        let at = self.app.now();
        let tx = self.app.db.begin().await?;
        if !repository::change_server(&tx, server_id, ServerPatch { last_seen_at: Some(at), ..facts }, at).await? {
            return Err(no_such_server());
        }
        let before = repository::list_plugins(&tx, server_id).await?;
        let mut before: HashMap<&str, &InstalledPlugin> =
            before.iter().map(|plugin| (plugin.plugin_id.as_str(), plugin)).collect();
        let reported: HashSet<String> = plugins.iter().map(|plugin| plugin.plugin_id.clone()).collect();
        repository::delete_plugins(&tx, server_id).await?;
        for plugin in plugins {
            let before = before.get(plugin.plugin_id.as_str()).copied();
            repository::save_plugin(&tx, server_id, &merged(plugin, before), at).await?;
        }
        // An install the panel asked for is not on the server yet, so no report names it.
        before.retain(|id, plugin| {
            !reported.contains(*id) && plugin.installed_version.is_none() && plugin.desired_version.is_some()
        });
        for plugin in before.into_values() {
            repository::save_plugin(&tx, server_id, plugin, at).await?;
        }
        Ok(tx.commit().await?)
    }

    /// Asks for a version of a plugin, or for none. A product or version that is not there
    /// is refused now, while the person still looks at the form.
    pub async fn set_desired_version(
        &self,
        server: &ServerRecord,
        plugin_id: &str,
        version: Option<String>,
        product: Option<&str>,
    ) -> Result<()> {
        let mut product_id = None;
        if let Some(product) = product {
            let product = self.products.visible(product, Some(&server.owner_account_id)).await?;
            if let Some(version) = &version {
                self.products.require_version(&product.id, version).await?;
            }
            product_id = Some(product.id);
        }

        let at = self.app.now();
        let tx = self.begin_change(&server.id, at).await?;
        let plugin = match repository::find_plugin(&tx, &server.id, plugin_id).await? {
            Some(before) => InstalledPlugin {
                state: state_of(version.as_deref(), before.installed_version.as_deref()).to_owned(),
                product_id: product_id.or(before.product_id),
                desired_version: version,
                ..before
            },
            // A row without an installed version is an install.
            None => InstalledPlugin {
                plugin_id: plugin_id.to_owned(),
                product_id,
                installed_version: None,
                installed_sha256: None,
                desired_version: version,
                state: PENDING_UPDATE.to_owned(),
                last_error: None,
            },
        };
        repository::save_plugin(&tx, &server.id, &plugin, at).await?;
        Ok(tx.commit().await?)
    }

    pub async fn mark_for_deletion(&self, server_id: &str, plugin_id: &str) -> Result<()> {
        let at = self.app.now();
        let tx = self.begin_change(server_id, at).await?;
        if !repository::mark_for_deletion(&tx, server_id, plugin_id, at).await? {
            return Err(Error::not_found("plugin_not_found", "That server does not have that plugin."));
        }
        Ok(tx.commit().await?)
    }

    /// A transaction for a change of the plugins of a server. It waits for a report that is
    /// being written, which would undo the change.
    async fn begin_change(&self, server_id: &str, at: Timestamp) -> Result<Tx> {
        let tx = self.app.db.begin().await?;
        if !repository::change_server(&tx, server_id, ServerPatch::default(), at).await? {
            return Err(no_such_server());
        }
        Ok(tx)
    }

    /// Records what became of an action. A deletion that worked removes the plugin.
    pub async fn report_outcome(
        &self,
        server_id: &str,
        plugin_id: &str,
        state: &str,
        error: Option<&str>,
    ) -> Result<()> {
        let at = self.app.now();
        let tx = self.begin_change(server_id, at).await?;
        let is_done = state == INSTALLED && error.is_none();
        if !is_done || !repository::delete_marked_plugin(&tx, server_id, plugin_id).await? {
            repository::set_state(&tx, server_id, plugin_id, state, error, at).await?;
        }
        Ok(tx.commit().await?)
    }

    /// Everything a server has to do, with what it needs to do it.
    pub async fn desired_state(&self, server: &ServerRecord) -> Result<Value> {
        let mut actions = Vec::new();
        for plugin in repository::list_plugins(&self.app.db, &server.id).await? {
            if plugin.state == PENDING_DELETE {
                actions.push(json!({ "action": "delete", "plugin_id": plugin.plugin_id }));
                continue;
            }
            match self.installation(server, &plugin).await {
                Ok(action) => actions.extend(action),
                // The product or the version is gone, so there is nothing to download.
                Err(Error::Api(_)) => {}
                Err(defect) => return Err(defect),
            }
        }
        Ok(json!({ "actions": actions, "poll_after_seconds": POLL_SECONDS }))
    }

    /// The install or update a plugin waits for. A version that is not newer than the
    /// installed one is left alone: an old wish must not turn a server back.
    async fn installation(&self, server: &ServerRecord, plugin: &InstalledPlugin) -> Result<Option<Value>> {
        let (Some(desired), Some(product_id)) = (&plugin.desired_version, &plugin.product_id) else {
            return Ok(None);
        };
        let installed = plugin.installed_version.as_deref();
        if installed.is_some_and(|installed| !is_newer_than(desired, installed)) {
            return Ok(None);
        }
        let product = self.products.visible(product_id, Some(&server.owner_account_id)).await?;
        let version = self.products.require_version(&product.id, desired).await?;
        let file = self.products.require_file(&version.id).await?;
        Ok(Some(json!({
            "action": if installed.is_none() { "install" } else { "update" },
            "plugin_id": plugin.plugin_id,
            "product_id": product.id,
            "from_version": installed,
            "to_version": version.version,
            // A published version holds nothing a URL would have to escape.
            "download_url": format!("/api/v1/products/{}/versions/{}/download", product.id, version.version),
            "sha256": file.sha256,
            "size_bytes": file.size_bytes,
        })))
    }
}
