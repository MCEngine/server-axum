//! Writing and reading the audit log and the fleet log.

use axum::extract::FromRef;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::db::{Insert, insert, sql};
use crate::error::Result;
use crate::modules::auth::Actor;
use crate::state::AppState;
use crate::util::clock::Timestamp;
use crate::util::ids::ulid;

#[derive(Clone, Copy, Debug)]
pub enum SubjectType {
    Account,
    Org,
    Product,
    ProductVersion,
    Server,
    Token,
    News,
}

impl SubjectType {
    pub fn name(self) -> &'static str {
        match self {
            Self::Account => "account",
            Self::Org => "org",
            Self::Product => "product",
            Self::ProductVersion => "product_version",
            Self::Server => "server",
            Self::Token => "token",
            Self::News => "news",
        }
    }
}

/// One thing somebody did.
pub struct AuditEntry<'a> {
    pub actor: Option<&'a Actor>,
    pub subject: (SubjectType, &'a str),
    pub action: &'a str,
    pub metadata: Option<Value>,
    pub ip: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FleetAction {
    VersionCheck,
    Download,
    Install,
    Update,
    Delete,
    Failed,
}

impl FleetAction {
    pub fn name(self) -> &'static str {
        match self {
            Self::VersionCheck => "version_check",
            Self::Download => "download",
            Self::Install => "install",
            Self::Update => "update",
            Self::Delete => "delete",
            Self::Failed => "failed",
        }
    }
}

/// One thing a Minecraft server did.
pub struct FleetEntry<'a> {
    pub server_id: &'a str,
    pub action: FleetAction,
    pub product_id: Option<&'a str>,
    pub version_id: Option<&'a str>,
    pub detail: Option<Value>,
    pub bytes_sent: Option<i64>,
}

/// Whose events are read.
pub enum Trail<'a> {
    /// What happened to an organization.
    Org(&'a str),
    /// What an account did, to anything.
    Actor(&'a str),
}

#[derive(Clone, Debug, Deserialize)]
pub struct AuditRow {
    pub id: String,
    pub actor_account_id: Option<String>,
    pub actor_token_id: Option<String>,
    pub subject_type: String,
    pub subject_id: String,
    pub action: String,
    /// JSON text.
    pub metadata: Option<String>,
    pub ip: Option<String>,
    pub created_at: Timestamp,
}

#[derive(Clone, Debug, Deserialize)]
pub struct FleetRow {
    pub id: String,
    pub server_id: String,
    pub product_id: Option<String>,
    pub version_id: Option<String>,
    pub action: String,
    /// JSON text.
    pub detail: Option<String>,
    pub bytes_sent: Option<i64>,
    pub created_at: Timestamp,
}

#[derive(Clone)]
pub struct AuditService(AppState);

impl FromRef<AppState> for AuditService {
    fn from_ref(app: &AppState) -> Self {
        Self(app.clone())
    }
}

impl AuditService {
    /// Records an action that already happened. It never fails: a problem with the log
    /// must not turn a finished request into an error, so it is only logged.
    pub async fn record(&self, entry: AuditEntry<'_>) {
        let (subject_type, subject_id) = entry.subject;
        self.write(
            insert("audit_events")
                .set("actor_account_id", entry.actor.map(|actor| actor.account_id.as_str()))
                .set("actor_token_id", entry.actor.and_then(Actor::token_id))
                .set("subject_type", subject_type.name())
                .set("subject_id", subject_id)
                .set("action", entry.action)
                .set("metadata", entry.metadata)
                .set("ip", entry.ip),
        )
        .await;
    }

    /// Records what a server did, under the same promise as `record`.
    pub async fn record_fleet(&self, entry: FleetEntry<'_>) {
        self.write(
            insert("fleet_events")
                .set("server_id", entry.server_id)
                .set("product_id", entry.product_id)
                .set("version_id", entry.version_id)
                .set("action", entry.action.name())
                .set("detail", entry.detail)
                .set("bytes_sent", entry.bytes_sent),
        )
        .await;
    }

    async fn write(&self, event: Insert) {
        if let Err(error) = self.0.db.execute(event.set("id", ulid()).set("created_at", self.0.now())).await {
            self.0.logger.error("audit write failed", json!({ "error": error.to_string() }));
        }
    }

    /// The newest events of a trail first, after `cursor`.
    pub async fn read(&self, trail: Trail<'_>, limit: i64, cursor: Option<&str>) -> Result<Vec<AuditRow>> {
        let columns =
            "id, actor_account_id, actor_token_id, subject_type, subject_id, action, metadata, ip, created_at";
        let events = sql(format!("select {columns} from audit_events where "));
        let query = match trail {
            Trail::Org(id) => events.push("subject_type = 'org' and subject_id = ?").bind(id),
            Trail::Actor(id) => events.push("actor_account_id = ?").bind(id),
        };
        let query = query.push_some(" and id < ?", cursor).push(" order by id desc limit ?").bind(limit);
        Ok(self.0.db.fetch_all(query).await?)
    }

    /// Whether a Minecraft server belongs to an account.
    pub async fn owns_server(&self, account_id: &str, server_id: &str) -> Result<bool> {
        let query = sql("select id from minecraft_servers where id = ? and owner_account_id = ?");
        let server: Option<Value> = self.0.db.fetch_optional(query.bind(server_id).bind(account_id)).await?;
        Ok(server.is_some())
    }

    /// The newest events of one server first, after `cursor`.
    pub async fn read_fleet(&self, server_id: &str, limit: i64, cursor: Option<&str>) -> Result<Vec<FleetRow>> {
        let columns = "id, server_id, product_id, version_id, action, detail, bytes_sent, created_at";
        let query = sql(format!("select {columns} from fleet_events where server_id = ?"))
            .bind(server_id)
            .push_some(" and id < ?", cursor)
            .push(" order by id desc limit ?")
            .bind(limit);
        Ok(self.0.db.fetch_all(query).await?)
    }
}
