//! What may happen to a product and its versions, and who may see them.

use std::collections::HashMap;

use axum::extract::FromRef;
use bytes::Bytes;
use serde_json::json;

use super::jar::{inspect_jar, safe_file_name};
use super::repository::{
    self, Compatibility, FileRecord, NewFile, NewProduct, NewVersion, ProductPatch, ProductRecord, VersionRecord,
};
use super::validation::is_reserved_slug;
use super::view::JAR_TYPE;
use crate::db;
use crate::error::{Error, Result};
use crate::modules::auth::{Actor, Scope};
use crate::modules::identity::validation::COOLDOWN_DAYS;
use crate::modules::identity::{IdentityService, OrgRole, OrgSettingsRecord};
use crate::state::AppState;
use crate::storage::StoredObject;
use crate::util::clock::Timestamp;
use crate::util::ids::ulid;
use crate::util::version::normalize_version;

/// The length of the column `product_versions.version_norm`.
const MAX_VERSION_NORM: usize = 64;

#[derive(Clone)]
pub struct ProductService {
    app: AppState,
    identity: IdentityService,
}

impl FromRef<AppState> for ProductService {
    fn from_ref(app: &AppState) -> Self {
        Self { app: app.clone(), identity: IdentityService::from_ref(app) }
    }
}

/// A jar to publish as a version.
pub struct Upload<'a> {
    pub version: &'a str,
    pub channel: &'static str,
    pub changelog: Option<String>,
    pub compatibility: Vec<Compatibility>,
    pub file_name: &'a str,
    pub bytes: Bytes,
    /// Who sent it, or nobody when it was a token.
    pub uploaded_by: Option<&'a str>,
}

/// The files of some versions and what these run on, by the id of the version.
pub struct Contents {
    pub files: HashMap<String, FileRecord>,
    pub compatibility: HashMap<String, Vec<Compatibility>>,
}

fn no_such_product() -> Error {
    Error::not_found("product_not_found", "No such product.")
}

fn no_such_version() -> Error {
    Error::not_found("version_not_found", "No such version.")
}

/// Names the reason when the database refused a slug that another product has.
fn slug_error(error: db::Error, slug: &str) -> Error {
    if error.as_database_error().is_some_and(|error| error.is_unique_violation()) {
        return Error::conflict("product_slug_taken", format!("The product id \"{slug}\" is already in use."));
    }
    error.into()
}

fn assert_not_reserved(slug: &str) -> Result<()> {
    if is_reserved_slug(slug) {
        return Err(Error::conflict("product_slug_reserved", format!("The product id \"{slug}\" is reserved.")));
    }
    Ok(())
}

fn assert_no_cooldown(product: &ProductRecord, now: Timestamp) -> Result<()> {
    let Some(last) = product.slug_changed_at else { return Ok(()) };
    let elapsed = now.days_since(last);
    if elapsed >= COOLDOWN_DAYS as f64 {
        return Ok(());
    }
    let message = format!(
        "This product's id was changed {} days ago and can be changed again in {} days.",
        elapsed.floor(),
        (COOLDOWN_DAYS as f64 - elapsed).ceil()
    );
    let details = json!({ "changed_at": last, "available_at": last.plus_days(COOLDOWN_DAYS) });
    Err(Error::conflict("product_slug_cooldown", message).with(details))
}

impl ProductService {
    /// A product by its id or its slug, as one caller may see it. A private one is missing
    /// for everybody outside its organization, so that nobody learns that it exists.
    pub async fn visible(&self, id_or_slug: &str, caller_id: Option<&str>) -> Result<ProductRecord> {
        let product = self.resolve(id_or_slug).await?;
        if product.visibility != "private" {
            return Ok(product);
        }
        let caller_id = caller_id.ok_or_else(no_such_product)?;
        match self.identity.require_role(&product.owner_org_id, caller_id, OrgRole::Member).await {
            Ok(_) => Ok(product),
            Err(Error::Api(_)) => Err(no_such_product()),
            Err(defect) => Err(defect),
        }
    }

    /// The id goes first: MySQL compares without case, so there a slug can be written that
    /// equals the id of somebody else's product, and must not take its place.
    async fn resolve(&self, id_or_slug: &str) -> Result<ProductRecord> {
        let db = &self.app.db;
        if let Some(product) = repository::find_by_id(db, id_or_slug).await? {
            return Ok(product);
        }
        repository::find_by_slug(db, id_or_slug).await?.ok_or_else(no_such_product)
    }

    /// Refuses ids of products that never existed.
    pub async fn assert_known(&self, mut ids: Vec<&str>) -> Result<()> {
        ids.sort_unstable();
        ids.dedup();
        if repository::count_products(&self.app.db, &ids).await? < ids.len() as i64 {
            return Err(no_such_product());
        }
        Ok(())
    }

    pub async fn search(&self, kind: Option<&str>, limit: i64, cursor: Option<&str>) -> Result<Vec<ProductRecord>> {
        Ok(repository::search(&self.app.db, kind, limit, cursor).await?)
    }

    pub async fn create(&self, new: NewProduct) -> Result<ProductRecord> {
        assert_not_reserved(&new.slug)?;
        let (id, slug) = (ulid(), new.slug.clone());
        repository::insert_product(&self.app.db, &id, new, self.app.now())
            .await
            .map_err(|error| slug_error(error, &slug))?;
        self.require(&id).await
    }

    pub async fn change(&self, id: &str, patch: ProductPatch) -> Result<ProductRecord> {
        repository::change_product(&self.app.db, id, patch, self.app.now()).await?;
        self.require(id).await
    }

    pub async fn change_slug(&self, product: ProductRecord, next: &str) -> Result<ProductRecord> {
        if product.slug == next {
            return Ok(product);
        }
        let now = self.app.now();
        assert_no_cooldown(&product, now)?;
        assert_not_reserved(next)?;

        let tx = self.app.db.begin().await?;
        let changed = repository::replace_slug(&tx, &product.id, &product.slug, next, now)
            .await
            .map_err(|error| slug_error(error, next))?;
        if !changed {
            // Somebody else changed it in the meantime.
            drop(tx);
            assert_no_cooldown(&self.require(&product.id).await?, now)?;
            return Err(no_such_product());
        }
        repository::insert_slug_history(&tx, &ulid(), &product.id, &product.slug, now).await?;
        tx.commit().await?;
        self.require(&product.id).await
    }

    /// Deletes a product with its versions when its slug is repeated. The dialog of the panel is a courtesy:
    /// this also stops a script.
    pub async fn remove(&self, product: &ProductRecord, repeated_slug: &str) -> Result<()> {
        if repeated_slug != product.slug {
            return Err(Error::bad_request(
                "confirmation_mismatch",
                "Repeat the product id exactly to confirm deletion.",
            ));
        }
        let (tx, now) = (self.app.db.begin().await?, self.app.now());
        // Waits for an upload that is being written, which would add another version.
        repository::lock_storage(&tx, &product.owner_org_id, now).await?;
        let versions = repository::list_versions(&tx, &product.id).await?;
        let ids: Vec<&str> = versions.iter().map(|version| version.id.as_str()).collect();
        let files = repository::list_files(&tx, &ids).await?;
        for id in ids {
            repository::delete_version(&tx, id).await?;
        }
        let bytes = files.iter().map(|file| file.size_bytes).sum();
        repository::release_storage(&tx, &product.owner_org_id, bytes).await?;
        repository::hide_product(&tx, &product.id, now).await?;
        tx.commit().await?;
        for file in &files {
            self.app.storage.delete(&file.storage_key).await?;
        }
        Ok(())
    }

    /// Every version, the highest first.
    pub async fn list_versions(&self, product_id: &str) -> Result<Vec<VersionRecord>> {
        Ok(repository::list_versions(&self.app.db, product_id).await?)
    }

    pub async fn require_version(&self, product_id: &str, version: &str) -> Result<VersionRecord> {
        repository::find_version(&self.app.db, product_id, version).await?.ok_or_else(no_such_version)
    }

    pub async fn latest(&self, product_id: &str, channel: &str) -> Result<VersionRecord> {
        repository::find_latest(&self.app.db, product_id, channel)
            .await?
            .ok_or_else(|| Error::not_found("version_not_found", format!("That product has no {channel} version yet.")))
    }

    pub async fn require_file(&self, version_id: &str) -> Result<FileRecord> {
        repository::find_file(&self.app.db, version_id)
            .await?
            .ok_or_else(|| Error::not_found("file_not_found", "That version has no file."))
    }

    pub async fn contents_of(&self, versions: &[VersionRecord]) -> Result<Contents> {
        let ids: Vec<&str> = versions.iter().map(|version| version.id.as_str()).collect();
        let files = repository::list_files(&self.app.db, &ids).await?;
        let mut compatibility: HashMap<String, Vec<Compatibility>> = HashMap::new();
        for (version_id, entry) in repository::list_compatibility(&self.app.db, &ids).await? {
            compatibility.entry(version_id).or_default().push(entry);
        }
        Ok(Contents { files: files.into_iter().map(|file| (file.version_id.clone(), file)).collect(), compatibility })
    }

    /// Checks a jar, stores it and publishes it as the latest version of its channel.
    pub async fn publish(
        &self,
        product: &ProductRecord,
        settings: &OrgSettingsRecord,
        upload: Upload<'_>,
    ) -> Result<VersionRecord> {
        inspect_jar(&upload.bytes, &product.kind)?;
        // Before the transaction: an object nothing refers to can be cleaned up, a version
        // without its jar cannot.
        let stored = self.app.storage.put(upload.bytes.clone()).await?;
        let version = upload.version;
        let published = self.insert_version(product, settings, upload, &stored).await;
        if let Err(Error::Api(_)) = published {
            self.app.storage.delete(&stored.key).await?;
        }
        published?;
        self.require_version(&product.id, version).await
    }

    /// Two uploads of one organization come after one another: the claim of storage holds
    /// its row until the transaction ends, and what follows sees the work of the first.
    async fn insert_version(
        &self,
        product: &ProductRecord,
        settings: &OrgSettingsRecord,
        upload: Upload<'_>,
        stored: &StoredObject,
    ) -> Result<()> {
        let (tx, at, version_id) = (self.app.db.begin().await?, self.app.now(), ulid());
        let size_bytes = i64::try_from(stored.size_bytes).map_err(Error::internal)?;
        let has_room = repository::claim_storage(&tx, &product.owner_org_id, size_bytes, at).await?;
        if repository::find_by_id(&tx, &product.id).await?.is_none() {
            return Err(no_such_product()); // Deleted during the upload.
        }
        if repository::find_version(&tx, &product.id, upload.version).await?.is_some() {
            let message = format!("Version {} has already been published for this product.", upload.version);
            return Err(Error::conflict("version_exists", message));
        }
        if !has_room {
            let message = "This organization has no room left for that upload.";
            return Err(Error::insufficient_storage("quota_exceeded", message)
                .with(json!({ "required_bytes": size_bytes, "quota_bytes": settings.storage_quota_bytes })));
        }

        repository::clear_latest(&tx, &product.id, upload.channel).await?;
        let version = NewVersion {
            id: &version_id,
            product_id: &product.id,
            version: upload.version,
            version_norm: normalize_version(upload.version).chars().take(MAX_VERSION_NORM).collect(),
            channel: upload.channel,
            changelog: upload.changelog,
        };
        repository::insert_version(&tx, version, at).await?;
        let file = NewFile {
            file_name: safe_file_name(upload.file_name),
            storage_key: &stored.key,
            size_bytes,
            sha256: &stored.sha256,
            content_type: JAR_TYPE,
            uploaded_by: upload.uploaded_by,
            upload_source: if upload.uploaded_by.is_some() { "web" } else { "ci" },
        };
        repository::insert_file(&tx, &version_id, file, at).await?;
        for entry in upload.compatibility {
            repository::insert_compatibility(&tx, &version_id, entry).await?;
        }
        Ok(tx.commit().await?)
    }

    pub async fn delete_version(&self, product: &ProductRecord, version: &str) -> Result<()> {
        let version = self.require_version(&product.id, version).await?;
        let file = repository::find_file(&self.app.db, &version.id).await?;

        let tx = self.app.db.begin().await?;
        repository::lock_storage(&tx, &product.owner_org_id, self.app.now()).await?;
        if !repository::delete_version(&tx, &version.id).await? {
            // Deleted twice at once: the storage is given back once.
            return Err(no_such_version());
        }
        if let Some(file) = &file {
            repository::release_storage(&tx, &product.owner_org_id, file.size_bytes).await?;
        }
        if version.is_latest {
            repository::name_latest(&tx, &product.id, &version.channel).await?;
        }
        tx.commit().await?;
        if let Some(file) = &file {
            self.app.storage.delete(&file.storage_key).await?;
        }
        Ok(())
    }

    pub async fn count_download(&self, product_id: &str) -> Result<()> {
        Ok(repository::count_download(&self.app.db, product_id).await?)
    }

    /// Asks a token for the scope that reads artifacts when a product is private.
    pub fn assert_readable(&self, product: &ProductRecord, actor: Option<&Actor>) -> Result<()> {
        match actor {
            Some(actor) if product.visibility == "private" => actor.require_scope(Scope::ArtifactRead),
            _ => Ok(()),
        }
    }

    async fn require(&self, id: &str) -> Result<ProductRecord> {
        repository::find_by_id(&self.app.db, id).await?.ok_or_else(no_such_product)
    }
}
