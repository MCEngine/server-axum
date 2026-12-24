//! Every statement about installed packages.

use serde::{Deserialize, Serialize};

use crate::db::{Db, Error, insert, sql};
use crate::util::clock::Timestamp;

#[derive(Deserialize, Serialize)]
pub struct Package {
    pub platform: String,
    pub project_id: String,
    pub version_id: String,
    pub version: String,
    pub file_name: String,
    /// When it was installed, as the plugin wrote it.
    #[serde(rename(deserialize = "installed_time"))]
    pub installed_at: String,
}

pub async fn list(db: &Db, server_id: &str, platform: Option<&str>) -> Result<Vec<Package>, Error> {
    let query = sql("select platform, project_id, version_id, version, file_name, installed_time \
                     from mcpackage_packages where server_id = ?")
    .bind(server_id)
    .push_some(" and platform = ?", platform)
    .push(" order by platform, project_id");
    db.fetch_all(query).await
}

pub async fn record(db: &Db, server_id: &str, package: Package, at: Timestamp) -> Result<(), Error> {
    let row = insert("mcpackage_packages")
        .set("server_id", server_id)
        .set("platform", package.platform)
        .set("project_id", package.project_id)
        .set("version_id", package.version_id)
        .set("version", package.version)
        .set("file_name", package.file_name)
        .set("installed_time", package.installed_at)
        .set("updated_at", at)
        .or_update(
            &["server_id", "platform", "project_id"],
            &["version_id", "version", "file_name", "installed_time", "updated_at"],
        );
    db.execute(row).await.map(drop)
}

pub async fn remove(db: &Db, server_id: &str, platform: &str, project_id: &str) -> Result<(), Error> {
    let delete = sql("delete from mcpackage_packages where server_id = ? and platform = ? and project_id = ?");
    db.execute(delete.bind(server_id).bind(platform).bind(project_id)).await.map(drop)
}
