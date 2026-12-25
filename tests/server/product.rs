//! Tests of `product`.

use serde::Deserialize;
use serde_json::{Value, json};
use server_axum::db::{sql, update};
use server_axum::modules::auth::{AuthService, Device, NewApiToken};
use server_axum::modules::identity::{IdentityService, OrgSettingsRecord};
use server_axum::modules::product::inspect_jar;
use server_axum::util::digest::sha256_hex;

use crate::support::database::every_database;
use crate::support::server::{PASSWORD, Person, TestRequest, TestServer};
use crate::support::zip::{Entry, bukkit_jar, entry, fabric_jar, zip};

/// An API token of a person.
pub async fn token(server: &TestServer, owner: &Person, scopes: &[&str]) -> String {
    let scopes: Vec<_> = scopes.iter().map(|&scope| scope.to_owned()).collect();
    let (owner_account_id, created_by) = (owner.id.as_str(), owner.id.as_str());
    let new = NewApiToken { owner_account_id, created_by, name: "a token", scopes: &scopes, expires_in_days: None };
    server.service::<AuthService>().create_api_token(new).await.unwrap().0
}

/// The organization `acme` of this person, with the plugin `acme-tools`: the path of it.
pub async fn acme_tools(server: &TestServer, owner: &Person) -> String {
    server.service::<IdentityService>().create_org("acme", "Acme", &owner.id).await.unwrap();
    let created = server.post("/api/v1/products").by(owner).json(new_product("acme-tools")).expect(201).await;
    format!("/api/v1/products/{}", created["id"].as_str().unwrap())
}

fn new_product(slug: &str) -> Value {
    json!({
        "slug": slug,
        "orgHandle": "acme",
        "name": "Acme Tools",
        "summary": "Tools for servers.",
        "kind": "bukkit_plugin",
    })
}

/// The upload of a jar as one version of a product.
pub fn upload<'a>(server: &'a TestServer, product: &str, version: &str) -> TestRequest<'a> {
    upload_file(server, product, version, &bukkit_jar("Example", "1.0.0"))
}

fn upload_file<'a>(server: &'a TestServer, product: &str, version: &str, jar: &[u8]) -> TestRequest<'a> {
    let request = server.put(&format!("{product}/versions/{version}"));
    request.multipart(&[], ("file", &format!("AcmeTools-{version}.jar"), jar))
}

async fn seeded(server: &TestServer) -> (Person, String) {
    let publisher = server.register("publisher").await;
    let product = acme_tools(server, &publisher).await;
    (publisher, product)
}

async fn settings(server: &TestServer) -> OrgSettingsRecord {
    let identity = server.service::<IdentityService>();
    identity.org_settings(&identity.by_handle("acme").await.unwrap().id).await.unwrap()
}

/// How many rows of a table there are.
async fn count(server: &TestServer, table: &str) -> i64 {
    #[derive(Deserialize)]
    struct Count {
        found: i64,
    }
    server.state.db.fetch_one::<Count>(sql(format!("select count(*) as found from {table}"))).await.unwrap().found
}

#[derive(Deserialize)]
struct File {
    file_name: String,
    storage_key: String,
    upload_source: String,
    uploaded_by: Option<String>,
}

async fn only_file(server: &TestServer) -> File {
    let files = sql("select file_name, storage_key, upload_source, uploaded_by from product_files");
    server.state.db.fetch_one(files).await.unwrap()
}

every_database! {
    async fn creates_a_product_that_is_found_by_id_and_by_slug(server: TestServer) {
        let (publisher, product) = seeded(&server).await;
        let read = server.get(&product).expect(200).await;
        let names: Vec<_> = read.as_object().unwrap().keys().map(String::as_str).collect();
        // An empty field is left out, and is not null.
        assert_eq!(names, [
            "id", "slug", "name", "summary", "kind", "visibility", "owner_org_id", "downloads_count", "created_at",
            "updated_at",
        ]);
        assert_eq!((&read["slug"], &read["visibility"]), (&json!("acme-tools"), &json!("public")));
        assert_eq!(server.get("/api/v1/products/acme-tools").expect(200).await, read);

        let again = server.post("/api/v1/products").by(&publisher).json(new_product("acme-tools"));
        again.expect_error(409, "product_slug_taken").await;
        let reserved = server.post("/api/v1/products").by(&publisher).json(new_product("settings"));
        reserved.expect_error(409, "product_slug_reserved").await;

        #[derive(Deserialize)]
        struct Event {
            action: String,
            subject_id: String,
        }
        let event: Event = server.state.db.fetch_one(sql("select action, subject_id from audit_events")).await.unwrap();
        assert_eq!((json!(event.subject_id), event.action.as_str()), (read["owner_org_id"].clone(), "product.created"));
    }

    async fn publishes_a_jar_with_its_checksum(server: TestServer) {
        let (publisher, product) = seeded(&server).await;
        let runs_on = r#"[{"platform":"paper","minecraftVersion":"26.4"},{"platform":"folia","minecraftVersion":"26.3"},
            {"platform":"paper","minecraftVersion":"26.4"}]"#;
        let jar = bukkit_jar("Example", "1.0.0");
        let request = server.put(&format!("{product}/versions/1.0.0")).by(&publisher);
        let fields = [("changelog", "First."), ("compatibility", runs_on)];
        let published = request.multipart(&fields, ("file", "AcmeTools.jar", &jar)).expect(201).await;
        let expected = json!({
            "version": "1.0.0",
            "channel": "release",
            "is_latest": true,
            "published_at": "2026-01-01T00:00:00.000Z",
            "compatibility": [
                { "platform": "folia", "minecraft_version": "26.3" },
                { "platform": "paper", "minecraft_version": "26.4" },
            ],
            "changelog": "First.",
            "file": {
                "name": "AcmeTools.jar",
                "size_bytes": jar.len(),
                "sha256": sha256_hex(&jar),
            },
        });
        assert_eq!(published.to_string(), expected.to_string());
        // One address, whichever method is used.
        assert_eq!(server.get(&format!("{product}/versions/1.0.0")).expect(200).await, expected);

        upload(&server, &product, "1.0.0").by(&publisher).expect_error(409, "version_exists").await;
        assert_eq!(server.storage.count(), 1);
    }

    async fn the_newest_upload_of_a_channel_is_its_latest(server: TestServer) {
        let (publisher, product) = seeded(&server).await;
        for version in ["1.9.0", "1.10.0"] {
            upload(&server, &product, version).by(&publisher).expect(201).await;
        }
        let beta = server.put(&format!("{product}/versions/2.0.0-beta.1")).by(&publisher);
        let jar = bukkit_jar("Example", "2.0.0");
        beta.multipart(&[("channel", "beta")], ("file", "a.jar", &jar)).expect(201).await;

        let listed = server.get(&format!("{product}/versions")).expect(200).await;
        let versions: Vec<_> =
            listed["data"].as_array().unwrap().iter().map(|v| (v["version"].clone(), v["is_latest"].clone())).collect();
        // By number, so 1.10 is above 1.9.
        let expected = [("2.0.0-beta.1", true), ("1.10.0", true), ("1.9.0", false)];
        assert_eq!(versions, expected.map(|(version, latest)| (json!(version), json!(latest))));

        let latest = format!("{product}/versions/latest");
        assert_eq!(server.get(&latest).expect(200).await["version"], "1.10.0");
        assert_eq!(server.get(&format!("{latest}?channel=beta")).expect(200).await["version"], "2.0.0-beta.1");
        let none = server.get(&format!("{latest}?channel=alpha")).expect_error(404, "version_not_found").await;
        assert_eq!(none["message"], "That product has no alpha version yet.");
        // Without its latest version, a channel falls back to the one before.
        server.delete(&format!("{product}/versions/1.10.0")).by(&publisher).expect(204).await;
        assert_eq!(server.get(&latest).expect(200).await["version"], "1.9.0");
        server.delete(&format!("{product}/versions/1.9.0")).by(&publisher).expect(204).await;
        server.get(&latest).expect_error(404, "version_not_found").await;
        let wrong = server.get(&format!("{latest}?channel=x")).expect_error(400, "validation_failed").await;
        let message = "Invalid enum value. Expected 'release' | 'beta' | 'alpha', received 'x'";
        assert_eq!(wrong["details"]["issues"], json!([{ "path": "", "message": message }]));
    }

    async fn publishes_from_ci_with_a_token(server: TestServer) {
        let (publisher, product) = seeded(&server).await;
        let reader = token(&server, &publisher, &["artifact:read"]).await;
        upload(&server, &product, "2.0.0").bearer(&reader).expect_error(403, "missing_scope").await;

        let ci = token(&server, &publisher, &["artifact:write"]).await;
        upload(&server, &product, "2.0.0").bearer(&ci).expect(201).await;
        let file = only_file(&server).await;
        // A token is nobody.
        assert_eq!((file.upload_source.as_str(), file.uploaded_by), ("ci", None));
        assert_eq!(file.file_name, "AcmeTools-2.0.0.jar");
        assert!(!file.storage_key.contains("AcmeTools"));
    }

    async fn charges_the_quota_and_gives_it_back(server: TestServer) {
        let (publisher, product) = seeded(&server).await;
        let size = bukkit_jar("Example", "1.0.0").len() as i64;
        let limit = async |column, bytes| {
            server.state.db.execute(update("org_settings", sql("1 = 1")).set(column, bytes)).await.unwrap();
        };
        limit("storage_quota_bytes", size).await;
        upload(&server, &product, "1.0.0").by(&publisher).expect(201).await;
        assert_eq!(settings(&server).await.storage_used_bytes, size);

        let full = upload(&server, &product, "1.1.0").by(&publisher).expect_error(507, "quota_exceeded").await;
        assert_eq!(full["details"], json!({ "required_bytes": size, "quota_bytes": size }));
        // The reason that matters more is given first.
        upload(&server, &product, "1.0.0").by(&publisher).expect_error(409, "version_exists").await;
        assert_eq!((server.storage.count(), settings(&server).await.storage_used_bytes), (1, size));

        let version = format!("{product}/versions/1.0.0");
        server.delete(&version).by(&publisher).expect(204).await;
        assert_eq!((server.storage.count(), settings(&server).await.storage_used_bytes), (0, 0));
        for table in ["product_versions", "product_files", "product_compatibility"] {
            assert_eq!(count(&server, table).await, 0, "{table}");
        }
        server.delete(&version).by(&publisher).expect_error(404, "version_not_found").await;

        limit("max_file_bytes", 10).await;
        upload(&server, &product, "1.0.0").by(&publisher).expect_error(413, "file_too_large").await;
    }

    async fn two_requests_at_once_count_once(server: TestServer) {
        let (publisher, product) = seeded(&server).await;
        let size = bukkit_jar("Example", "1.0.0").len() as i64;
        let publish = |version| upload(&server, &product, version).by(&publisher).send();
        let (a, b, c, d) = tokio::join!(publish("1.0.0"), publish("1.0.0"), publish("1.0.0"), publish("1.1.0"));
        let mut statuses = [a, b, c].map(|answer| answer.status.as_u16());
        statuses.sort_unstable();
        assert_eq!((statuses, d.status.as_u16()), ([201, 409, 409], 201));
        assert_eq!((server.storage.count(), settings(&server).await.storage_used_bytes), (2, size * 2));
        let latest = sql("select count(*) as found from product_versions where is_latest = ?").bind(true);
        assert_eq!(server.state.db.fetch_one::<Value>(latest).await.unwrap()["found"], 1);

        let version = format!("{product}/versions/1.0.0");
        let delete = || server.delete(&version).by(&publisher).send();
        let (a, b) = tokio::join!(delete(), delete());
        let mut statuses = [a, b].map(|answer| answer.status.as_u16());
        statuses.sort_unstable();
        assert_eq!(statuses, [204, 404]);
        assert_eq!(settings(&server).await.storage_used_bytes, size);

        let create = || server.post("/api/v1/products").by(&publisher).json(new_product("raced")).send();
        let (a, b) = tokio::join!(create(), create());
        let mut statuses = [a, b].map(|answer| answer.status.as_u16());
        statuses.sort_unstable();
        assert_eq!(statuses, [201, 409]);
    }

    async fn streams_a_jar_with_its_checksum_and_counts_it(server: TestServer) {
        let (publisher, product) = seeded(&server).await;
        let published = upload(&server, &product, "1.0.0").by(&publisher).expect(201).await;
        let answer = server.get(&format!("{product}/versions/1.0.0/download")).send().await;
        let jar = bukkit_jar("Example", "1.0.0");
        assert_eq!((answer.status.as_u16(), &answer.body[..]), (200, &jar[..]));
        let size = jar.len().to_string();
        for (name, value) in [
            ("content-type", "application/java-archive"),
            ("content-length", &size),
            ("x-artifact-size", &size),
            ("x-artifact-sha256", published["file"]["sha256"].as_str().unwrap()),
            ("content-disposition", "attachment; filename=\"AcmeTools-1.0.0.jar\""),
        ] {
            assert_eq!(answer.header(name), Some(value));
        }
        assert_eq!(server.get(&product).expect(200).await["downloads_count"], 1);
        server.get(&format!("{product}/versions/9.9.9/download")).expect_error(404, "version_not_found").await;
    }

    async fn a_version_a_server_downloaded_can_be_deleted(server: TestServer) {
        let (publisher, product) = seeded(&server).await;
        upload(&server, &product, "1.0.0").by(&publisher).expect(201).await;
        let new = json!({ "name": "survival" });
        let survival = server.post("/api/v1/fleet/servers").by(&publisher).json(new).expect(201).await;
        let (id, path) = (survival["id"].as_str().unwrap(), format!("{product}/versions/1.0.0"));
        // A server of nobody, and one without a caller, are not written down.
        for request in [
            server.get(&format!("{path}/download?server={id}")).by(&publisher),
            server.get(&format!("{path}/download?server=nope")).by(&publisher),
            server.get(&format!("{path}/download?server={id}")),
        ] {
            assert_eq!(request.send().await.status.as_u16(), 200);
        }
        assert_eq!(count(&server, "fleet_events where action = 'download' and version_id is not null").await, 1);

        server.delete(&path).by(&publisher).expect(204).await;
        assert_eq!(count(&server, "fleet_events where action = 'download' and version_id is null").await, 1);
    }

    async fn hides_a_private_product_like_a_missing_one(server: TestServer) {
        let (publisher, product) = seeded(&server).await;
        let stranger = server.register("stranger").await;
        upload(&server, &product, "1.0.0").by(&publisher).expect(201).await;
        server.patch(&product).by(&publisher).json(json!({ "visibility": "private" })).expect(200).await;

        let missing = server.get("/api/v1/products/does-not-exist").expect(404).await;
        assert_eq!(server.get(&product).expect(404).await, missing);
        assert_eq!(server.get(&product).by(&stranger).expect(404).await, missing);
        assert_eq!(server.get("/api/v1/products").expect(200).await, json!({ "data": [], "next_cursor": null }));
        server.get(&product).by(&publisher).expect(200).await;

        let download = format!("{product}/versions/1.0.0/download");
        server.get(&download).expect_error(404, "product_not_found").await;
        let writer = token(&server, &publisher, &["artifact:write"]).await;
        server.get(&download).bearer(&writer).expect_error(403, "missing_scope").await;
        for path in ["", "/versions", "/versions/1.0.0"] {
            server.get(&format!("{product}{path}")).bearer(&writer).expect_error(403, "missing_scope").await;
        }
        let reader = token(&server, &publisher, &["artifact:read"]).await;
        assert_eq!(server.get(&download).bearer(&reader).send().await.status.as_u16(), 200);

        server.patch(&product).by(&publisher).json(json!({ "visibility": "unlisted" })).expect(200).await;
        server.get(&download).expect_error(401, "artifact_read_required").await;
        server.get(&product).expect(200).await;
    }

    async fn changes_the_settings_of_a_product(server: TestServer) {
        let (publisher, product) = seeded(&server).await;
        let set = json!({ "repoUrl": "https://github.com/acme/tools", "description": "Long." });
        let changed = server.patch(&product).by(&publisher).json(set).expect(200).await;
        assert_eq!(changed["repo_url"], "https://github.com/acme/tools");
        let cleared = server.patch(&product).by(&publisher).json(json!({ "repoUrl": null })).expect(200).await;
        assert_eq!((cleared.get("repo_url"), &cleared["description"]), (None, &json!("Long.")));

        let unknown = server.patch(&product).by(&publisher).json(json!({ "slug": "x", "repoUrl": "x" }));
        let issues = &unknown.expect_error(400, "validation_failed").await["details"]["issues"];
        assert_eq!(issues, &json!([
            { "path": "repoUrl", "message": "Invalid url" },
            { "path": "", "message": "Unrecognized key(s) in object: 'slug'" },
        ]));
    }

    async fn changes_the_slug_and_locks_it_for_thirty_days(server: TestServer) {
        let (publisher, product) = seeded(&server).await;
        server.post("/api/v1/products").by(&publisher).json(new_product("other")).expect(201).await;
        let path = format!("{product}/slug");
        let rename = |slug: &str| server.put(&path).json(json!({ "slug": slug }));
        rename("other").by(&publisher).expect_error(409, "product_slug_taken").await;
        rename("api").by(&publisher).expect_error(409, "product_slug_reserved").await;
        assert_eq!(rename("acme-toolkit").by(&publisher).expect(200).await["slug"], "acme-toolkit");
        assert_eq!(count(&server, "product_slug_history where slug = 'acme-tools'").await, 1);

        let start = server.state.now();
        server.clock.set(start.plus_days(29));
        let error = rename("acme-kit").by(&publisher).expect_error(409, "product_slug_cooldown").await;
        assert_eq!(error["message"], "This product's id was changed 29 days ago and can be changed again in 1 days.");
        assert_eq!(error["details"]["available_at"], "2026-01-31T00:00:00.000Z");

        server.clock.set(start.plus_days(31));
        let auth = server.service::<AuthService>();
        let again = auth.login("publisher@example.com", PASSWORD, Device::default()).await.unwrap();
        rename("acme-kit").bearer(&again.access_token).expect(200).await;
    }

    async fn deletes_a_product_when_its_slug_is_repeated(server: TestServer) {
        let (publisher, product) = seeded(&server).await;
        let delete = |slug: &str| server.delete(&product).by(&publisher).json(json!({ "slug": slug }));
        for version in ["1.0.0", "1.1.0"] {
            upload(&server, &product, version).by(&publisher).expect(201).await;
        }
        delete("not-the-right-id").expect_error(400, "confirmation_mismatch").await;
        delete("acme-tools").expect(204).await;
        server.get(&product).expect_error(404, "product_not_found").await;
        assert_eq!((server.storage.count(), settings(&server).await.storage_used_bytes), (0, 0));
        assert_eq!(count(&server, "product_files").await, 0);
        // The slug stays taken.
        let again = server.post("/api/v1/products").by(&publisher).json(new_product("acme-tools"));
        again.expect_error(409, "product_slug_taken").await;
    }

    async fn no_slug_takes_the_place_of_an_id(server: TestServer) {
        let (publisher, product) = seeded(&server).await;
        // MySQL and MariaDB compare without case, so there this slug equals the id.
        let id = product.rsplit('/').next().unwrap();
        server.post("/api/v1/products").by(&publisher).json(new_product(&id.to_lowercase())).expect(201).await;
        assert_eq!(server.get(&product).expect(200).await["slug"], "acme-tools");
    }

    async fn pages_through_the_public_products_of_a_kind(server: TestServer) {
        let (publisher, _) = seeded(&server).await;
        let mut plugin = new_product("a-mod");
        plugin["kind"] = json!("mod_client");
        // Ids sort by the wall clock.
        tokio::time::sleep(std::time::Duration::from_millis(2)).await;
        server.post("/api/v1/products").by(&publisher).json(plugin).expect(201).await;

        let first = server.get("/api/v1/products?limit=1").expect(200).await;
        assert_eq!(first["data"][0]["slug"], "a-mod");
        let next = format!("/api/v1/products?limit=1&cursor={}", first["next_cursor"].as_str().unwrap());
        assert_eq!(server.get(&next).expect(200).await["data"][0]["slug"], "acme-tools");
        let mods = server.get("/api/v1/products?kind=mod_client").expect(200).await;
        assert_eq!((mods["data"].as_array().unwrap().len(), &mods["next_cursor"]), (1, &Value::Null));
    }
}

#[tokio::test]
async fn only_an_organization_owns_a_product() {
    let server = TestServer::with(&[]).await;
    let loner = server.register("loner").await;
    let mut product = new_product("solo");
    product["orgHandle"] = json!("loner");
    // A user account has no members, and a caller who is none is told nothing.
    server.post("/api/v1/products").by(&loner).json(product).expect_error(404, "account_not_found").await;
}

#[tokio::test]
async fn a_stranger_may_not_change_or_delete_anything() {
    let server = TestServer::with(&[]).await;
    let (publisher, product) = seeded(&server).await;
    upload(&server, &product, "1.0.0").by(&publisher).expect(201).await;
    let stranger = server.register("stranger").await;
    server.patch(&product).by(&stranger).json(json!({ "name": "Mine now" })).expect(404).await;
    server.delete(&product).by(&stranger).json(json!({ "slug": "acme-tools" })).expect(404).await;
    server.put(&format!("{product}/slug")).by(&stranger).json(json!({ "slug": "mine" })).expect(404).await;
    server.delete(&format!("{product}/versions/1.0.0")).by(&stranger).expect(404).await;
    upload(&server, &product, "1.1.0").by(&stranger).expect(404).await;
    // A token of the owner publishes, and does not delete.
    let ci = token(&server, &publisher, &["artifact:write"]).await;
    server.delete(&format!("{product}/versions/1.0.0")).bearer(&ci).expect_error(403, "session_required").await;
}

#[tokio::test]
async fn the_version_belongs_in_the_path() {
    let server = TestServer::with(&[]).await;
    let (publisher, product) = seeded(&server).await;
    let jar = bukkit_jar("Example", "1.2.3");
    let both = server.put(&format!("{product}/versions/1.2.2")).by(&publisher);
    both.multipart(&[("version", "1.2.3")], ("file", "a.jar", &jar)).expect_error(400, "version_in_body").await;
    upload(&server, &product, "latest").by(&publisher).expect_error(400, "validation_failed").await;
    let collection = server.post(&format!("{product}/versions")).by(&publisher);
    collection.multipart(&[("version", "1.0.0")], ("file", "a.jar", &jar)).expect_error(404, "route_not_found").await;
    assert_eq!((count(&server, "product_versions").await, server.storage.count()), (0, 0));

    // As long as a version may be, and longer than its sortable form.
    let long = format!("1.0.0-{}", "x".repeat(58));
    assert_eq!(upload(&server, &product, &long).by(&publisher).expect(201).await["version"], long);
}

#[tokio::test]
async fn names_what_is_wrong_with_the_compatibility_of_an_upload() {
    let server = TestServer::with(&[]).await;
    let (publisher, product) = seeded(&server).await;
    let jar = bukkit_jar("Example", "1.0.0");
    let refused = async |compatibility: &str, code: &str| {
        let request = server.put(&format!("{product}/versions/1.0.0")).by(&publisher);
        request.multipart(&[("compatibility", compatibility)], ("file", "a.jar", &jar)).expect_error(400, code).await
    };
    refused("[", "malformed_field").await;
    let issues = &refused(r#"[{"platform":"paper"}]"#, "validation_failed").await["details"]["issues"];
    assert_eq!(issues, &json!([{ "path": "0.minecraftVersion", "message": "Required" }]));
    let issues = &refused("null", "validation_failed").await["details"]["issues"];
    assert_eq!(issues, &json!([{ "path": "", "message": "Expected array, received null" }]));
}

#[tokio::test]
async fn stores_nothing_of_an_upload_it_refuses() {
    let server = TestServer::with(&[]).await;
    let (publisher, product) = seeded(&server).await;
    let evil = zip(&[entry("plugin.yml", b"name: Evil"), entry("../../../../etc/cron.d/payload", b"* * * * *")]);
    let escape = upload_file(&server, &product, "1.0.0", &evil).by(&publisher).expect_error(422, "unsafe_archive");
    assert_eq!(escape.await["details"], json!({ "entry": "../../../../etc/cron.d/payload" }));
    let other = upload_file(&server, &product, "1.0.0", &fabric_jar()).by(&publisher);
    other.expect_error(422, "wrong_artifact_kind").await;
    assert_eq!((count(&server, "product_versions").await, server.storage.count()), (0, 0));
}

#[tokio::test]
async fn downloads_a_jar_whose_name_has_any_letters() {
    let server = TestServer::with(&[]).await;
    let (publisher, product) = seeded(&server).await;
    let jar = bukkit_jar("Example", "1.0.0");
    let request = server.put(&format!("{product}/versions/1.0.0")).by(&publisher);
    request.multipart(&[], ("file", "プラグイン.jar", &jar)).expect(201).await;
    let answer = server.get(&format!("{product}/versions/1.0.0/download")).send().await;
    let disposition = answer.headers.get("content-disposition").unwrap();
    assert_eq!(disposition.as_bytes(), "attachment; filename=\"プラグイン.jar\"".as_bytes());
}

fn refusal(jar: &[u8], kind: &str) -> &'static str {
    inspect_jar(jar, kind).unwrap_err().code().unwrap()
}

#[test]
fn accepts_a_jar_with_a_descriptor_of_its_kind() {
    assert!(inspect_jar(&bukkit_jar("Example", "1.0.0"), "bukkit_plugin").is_ok());
    assert!(inspect_jar(&zip(&[entry("paper-plugin.yml", b"name: Example")]), "bukkit_plugin").is_ok());
    for descriptor in ["fabric.mod.json", "META-INF/mods.toml", "META-INF/neoforge.mods.toml"] {
        assert!(inspect_jar(&zip(&[entry(descriptor, b"{}")]), "mod_server").is_ok(), "{descriptor}");
    }
    assert_eq!(refusal(&fabric_jar(), "bukkit_plugin"), "wrong_artifact_kind");
    let message = inspect_jar(&bukkit_jar("Example", "1.0.0"), "mod_client").unwrap_err().to_string();
    let descriptors = "fabric.mod.json, META-INF/mods.toml, META-INF/neoforge.mods.toml";
    assert_eq!(message, format!("A mod client must contain one of: {descriptors}."));
}

#[test]
fn refuses_what_is_no_archive_or_a_broken_one() {
    assert_eq!(refusal(b"#!/bin/sh\nrm -rf /", "bukkit_plugin"), "not_a_jar");
    let mut broken = bukkit_jar("Example", "1.0.0");
    let directory = broken.windows(4).position(|bytes| bytes == b"PK\x01\x02").unwrap();
    broken[directory..directory + 4].copy_from_slice(&0xdead_beef_u32.to_le_bytes());
    assert_eq!(refusal(&broken, "bukkit_plugin"), "not_a_jar");
}

#[test]
fn refuses_an_archive_that_harms_who_unpacks_it() {
    let descriptor = entry("plugin.yml", b"name: Evil");
    let windows = entry("..\\..\\windows\\system32\\evil.dll", b"x");
    assert_eq!(refusal(&zip(&[descriptor, windows]), "bukkit_plugin"), "unsafe_archive");
    let link = Entry { unix_mode: 0xa1ff, ..entry("link", b"/etc/shadow") };
    assert_eq!(refusal(&zip(&[descriptor, link]), "bukkit_plugin"), "unsafe_archive");
    // Over the limit in all, and only over the plausible ratio.
    for declared in [4_000_000_000, 1_000_000] {
        let bomb = Entry { declared_size: Some(declared), ..entry("bomb", b"x") };
        assert_eq!(refusal(&zip(&[descriptor, bomb]), "bukkit_plugin"), "archive_too_large");
    }
    let names: Vec<String> = (0..20_000).map(|n| format!("f{n}")).collect();
    let entries: Vec<_> = std::iter::once(descriptor).chain(names.iter().map(|name| entry(name, b""))).collect();
    assert_eq!(refusal(&zip(&entries), "bukkit_plugin"), "archive_too_large");
}
