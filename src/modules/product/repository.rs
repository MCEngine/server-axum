//! Every statement of the product module.

use serde::Deserialize;

use crate::db::{Db, Error, insert, sql, update};
use crate::util::clock::Timestamp;

#[derive(Clone, Debug, Deserialize)]
pub struct ProductRecord {
    pub id: String,
    pub slug: String,
    pub owner_org_id: String,
    pub name: String,
    pub summary: String,
    pub description: Option<String>,
    pub kind: String,
    pub repo_url: Option<String>,
    pub homepage_url: Option<String>,
    pub license: Option<String>,
    pub visibility: String,
    pub slug_changed_at: Option<Timestamp>,
    pub downloads_count: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Clone, Debug, Deserialize)]
pub struct VersionRecord {
    pub id: String,
    pub version: String,
    pub channel: String,
    pub changelog: Option<String>,
    pub is_latest: bool,
    pub published_at: Option<Timestamp>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct FileRecord {
    pub version_id: String,
    pub file_name: String,
    pub storage_key: String,
    pub size_bytes: i64,
    pub sha256: String,
}

/// What a version runs on.
#[derive(Clone, Debug, Deserialize)]
pub struct Compatibility {
    pub platform: String,
    pub minecraft_version: String,
}

pub struct NewProduct {
    pub slug: String,
    pub owner_org_id: String,
    pub name: String,
    pub summary: String,
    pub description: Option<String>,
    pub kind: &'static str,
    pub repo_url: Option<String>,
    pub homepage_url: Option<String>,
    pub license: Option<String>,
    pub visibility: &'static str,
}

/// A change: nothing leaves a value alone, and `Some(None)` clears it.
pub struct ProductPatch {
    pub name: Option<String>,
    pub summary: Option<String>,
    pub description: Option<Option<String>>,
    pub repo_url: Option<Option<String>>,
    pub homepage_url: Option<Option<String>>,
    pub license: Option<Option<String>>,
    pub visibility: Option<&'static str>,
}

pub struct NewVersion<'a> {
    pub id: &'a str,
    pub product_id: &'a str,
    pub version: &'a str,
    pub version_norm: String,
    pub channel: &'static str,
    pub changelog: Option<String>,
}

pub struct NewFile<'a> {
    pub file_name: String,
    pub storage_key: &'a str,
    pub size_bytes: i64,
    pub sha256: &'a str,
    pub content_type: &'static str,
    pub uploaded_by: Option<&'a str>,
    pub upload_source: &'static str,
}

const LIVE_PRODUCT: &str = "select id, slug, owner_org_id, name, summary, description, kind, repo_url, homepage_url, \
    license, visibility, slug_changed_at, downloads_count, created_at, updated_at \
    from products where deleted_at is null";
const VERSION: &str = "select id, version, channel, changelog, is_latest, published_at from product_versions";
const FILE: &str = "select version_id, file_name, storage_key, size_bytes, sha256 from product_files";

pub async fn find_by_id(db: &Db, id: &str) -> Result<Option<ProductRecord>, Error> {
    db.fetch_optional(sql(LIVE_PRODUCT).push(" and id = ?").bind(id)).await
}

pub async fn find_by_slug(db: &Db, slug: &str) -> Result<Option<ProductRecord>, Error> {
    db.fetch_optional(sql(LIVE_PRODUCT).push(" and slug = ?").bind(slug)).await
}

/// Every public product, or those of one kind, the newest first and after `cursor`.
pub async fn search(
    db: &Db,
    kind: Option<&str>,
    limit: i64,
    cursor: Option<&str>,
) -> Result<Vec<ProductRecord>, Error> {
    let query = sql(LIVE_PRODUCT)
        .push(" and visibility = 'public'")
        .push_some(" and kind = ?", kind)
        .push_some(" and id < ?", cursor)
        .push(" order by id desc limit ?")
        .bind(limit);
    db.fetch_all(query).await
}

/// Which of these products exist, deleted ones too.
pub async fn count_products(db: &Db, ids: &[&str]) -> Result<i64, Error> {
    #[derive(Deserialize)]
    struct Count {
        found: i64,
    }
    let query = sql("select count(*) as found from products where id in ").push_list(ids.iter().copied());
    Ok(db.fetch_one::<Count>(query).await?.found)
}

pub async fn insert_product(db: &Db, id: &str, new: NewProduct, at: Timestamp) -> Result<(), Error> {
    let row = insert("products")
        .set("id", id)
        .set("slug", new.slug)
        .set("owner_org_id", new.owner_org_id)
        .set("name", new.name)
        .set("summary", new.summary)
        .set("description", new.description)
        .set("kind", new.kind)
        .set("repo_url", new.repo_url)
        .set("homepage_url", new.homepage_url)
        .set("license", new.license)
        .set("visibility", new.visibility)
        .set("created_at", at)
        .set("updated_at", at);
    db.execute(row).await.map(drop)
}

pub async fn change_product(db: &Db, id: &str, patch: ProductPatch, at: Timestamp) -> Result<(), Error> {
    let change = update("products", sql("id = ?").bind(id))
        .set_some("name", patch.name)
        .set_some("summary", patch.summary)
        .set_some("description", patch.description)
        .set_some("repo_url", patch.repo_url)
        .set_some("homepage_url", patch.homepage_url)
        .set_some("license", patch.license)
        .set_some("visibility", patch.visibility)
        .set("updated_at", at);
    db.execute(change).await.map(drop)
}

/// Gives a product another slug, unless it no longer has the one it is changed from.
pub async fn replace_slug(db: &Db, id: &str, from: &str, to: &str, at: Timestamp) -> Result<bool, Error> {
    let change = update("products", sql("id = ? and slug = ?").bind(id).bind(from));
    let changed = db.execute(change.set("slug", to).set("slug_changed_at", at).set("updated_at", at)).await?;
    Ok(changed > 0)
}

pub async fn insert_slug_history(db: &Db, id: &str, product_id: &str, slug: &str, at: Timestamp) -> Result<(), Error> {
    let row = insert("product_slug_history").set("id", id).set("product_id", product_id);
    db.execute(row.set("slug", slug).set("released_at", at)).await.map(drop)
}

/// The row stays: its slug remains taken, and the logs refer to it.
pub async fn hide_product(db: &Db, id: &str, at: Timestamp) -> Result<(), Error> {
    let change = update("products", sql("id = ?").bind(id)).set("deleted_at", at).set("updated_at", at);
    db.execute(change).await.map(drop)
}

/// In one statement, so two downloads at once count as two.
pub async fn count_download(db: &Db, product_id: &str) -> Result<(), Error> {
    let change =
        update("products", sql("id = ?").bind(product_id)).set_to("downloads_count", sql("downloads_count + 1"));
    db.execute(change).await.map(drop)
}

pub async fn list_versions(db: &Db, product_id: &str) -> Result<Vec<VersionRecord>, Error> {
    db.fetch_all(sql(VERSION).push(" where product_id = ? order by version_norm desc").bind(product_id)).await
}

pub async fn find_version(db: &Db, product_id: &str, version: &str) -> Result<Option<VersionRecord>, Error> {
    db.fetch_optional(sql(VERSION).push(" where product_id = ? and version = ?").bind(product_id).bind(version)).await
}

pub async fn find_latest(db: &Db, product_id: &str, channel: &str) -> Result<Option<VersionRecord>, Error> {
    let query = sql(VERSION).push(" where product_id = ? and channel = ? and is_latest = ?");
    db.fetch_optional(query.bind(product_id).bind(channel).bind(true)).await
}

/// Run it in a transaction with the version that takes the place.
pub async fn clear_latest(db: &Db, product_id: &str, channel: &str) -> Result<(), Error> {
    let latest = sql("product_id = ? and channel = ? and is_latest = ?").bind(product_id).bind(channel).bind(true);
    db.execute(update("product_versions", latest).set("is_latest", false)).await.map(drop)
}

/// Makes the version that was published last the latest of its channel, if one is left. Run
/// it in the transaction that deletes the one before.
pub async fn name_latest(db: &Db, product_id: &str, channel: &str) -> Result<(), Error> {
    let newest = sql(VERSION).push(" where product_id = ? and channel = ? order by published_at desc, id desc limit 1");
    let newest = db.fetch_optional::<VersionRecord>(newest.bind(product_id).bind(channel)).await?;
    let Some(newest) = newest else { return Ok(()) };
    db.execute(update("product_versions", sql("id = ?").bind(newest.id)).set("is_latest", true)).await.map(drop)
}

pub async fn insert_version(db: &Db, new: NewVersion<'_>, at: Timestamp) -> Result<(), Error> {
    let row = insert("product_versions")
        .set("id", new.id)
        .set("product_id", new.product_id)
        .set("version", new.version)
        .set("version_norm", new.version_norm)
        .set("channel", new.channel)
        .set("changelog", new.changelog)
        .set("is_latest", true)
        .set("published_at", at)
        .set("created_at", at);
    db.execute(row).await.map(drop)
}

pub async fn insert_file(db: &Db, version_id: &str, new: NewFile<'_>, at: Timestamp) -> Result<(), Error> {
    let row = insert("product_files")
        .set("version_id", version_id)
        .set("file_name", new.file_name)
        .set("storage_key", new.storage_key)
        .set("size_bytes", new.size_bytes)
        .set("sha256", new.sha256)
        .set("content_type", new.content_type)
        .set("uploaded_by", new.uploaded_by)
        .set("upload_source", new.upload_source)
        .set("created_at", at);
    db.execute(row).await.map(drop)
}

/// The same platform given twice counts once.
pub async fn insert_compatibility(db: &Db, version_id: &str, new: Compatibility) -> Result<(), Error> {
    let row = insert("product_compatibility")
        .set("version_id", version_id)
        .set("platform", new.platform)
        .set("minecraft_version", new.minecraft_version)
        .or_ignore(&["version_id", "platform", "minecraft_version"]);
    db.execute(row).await.map(drop)
}

pub async fn find_file(db: &Db, version_id: &str) -> Result<Option<FileRecord>, Error> {
    db.fetch_optional(sql(FILE).push(" where version_id = ?").bind(version_id)).await
}

pub async fn list_files(db: &Db, version_ids: &[&str]) -> Result<Vec<FileRecord>, Error> {
    db.fetch_all(sql(FILE).push(" where version_id in ").push_list(version_ids.iter().copied())).await
}

/// What each version runs on, with the id of the version.
pub async fn list_compatibility(db: &Db, version_ids: &[&str]) -> Result<Vec<(String, Compatibility)>, Error> {
    #[derive(Deserialize)]
    struct Row {
        version_id: String,
        #[serde(flatten)]
        compatibility: Compatibility,
    }
    let query = sql("select version_id, platform, minecraft_version from product_compatibility where version_id in ")
        .push_list(version_ids.iter().copied())
        .push(" order by platform, minecraft_version");
    let rows: Vec<Row> = db.fetch_all(query).await?;
    Ok(rows.into_iter().map(|row| (row.version_id, row.compatibility)).collect())
}

/// Deletes a version with everything of it, and says whether it was there. The events of
/// servers that downloaded it stay, and name it in their details. Run it in a transaction.
pub async fn delete_version(db: &Db, version_id: &str) -> Result<bool, Error> {
    let downloads = update("fleet_events", sql("version_id = ?").bind(version_id));
    db.execute(downloads.set("version_id", None::<String>)).await?;
    // MySQL 8 does not cascade.
    db.execute(sql("delete from product_compatibility where version_id = ?").bind(version_id)).await?;
    db.execute(sql("delete from product_files where version_id = ?").bind(version_id)).await?;
    Ok(db.execute(sql("delete from product_versions where id = ?").bind(version_id)).await? > 0)
}

/// Takes room for a file, and says whether there was enough. The check is the write, so
/// two uploads cannot both take the last of it.
pub async fn claim_storage(db: &Db, org_id: &str, bytes: i64, at: Timestamp) -> Result<bool, Error> {
    let has_room = sql("org_id = ? and storage_used_bytes + ? <= storage_quota_bytes").bind(org_id).bind(bytes);
    let claim =
        update("org_settings", has_room).set_to("storage_used_bytes", sql("storage_used_bytes + ?").bind(bytes));
    Ok(db.execute(claim.set("updated_at", at)).await? > 0)
}

/// Makes every other change of the storage of an organization wait for this transaction.
pub async fn lock_storage(db: &Db, org_id: &str, at: Timestamp) -> Result<(), Error> {
    db.execute(update("org_settings", sql("org_id = ?").bind(org_id)).set("updated_at", at)).await.map(drop)
}

pub async fn release_storage(db: &Db, org_id: &str, bytes: i64) -> Result<(), Error> {
    let settings = update("org_settings", sql("org_id = ?").bind(org_id));
    db.execute(settings.set_to("storage_used_bytes", sql("storage_used_bytes - ?").bind(bytes))).await.map(drop)
}
