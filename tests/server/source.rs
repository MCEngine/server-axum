//! Tests of `source`.

use serde_json::{Value, json};
use server_axum::db::sql;
use server_axum::util::digest::sha256_hex;

use crate::product::token;
use crate::support::database::every_database;
use crate::support::server::{Person, TestRequest, TestServer};
use crate::support::zip::{bukkit_jar, fabric_jar};

const JAR_URL: &str = "https://example.com/Tools-1.0.0.jar";

fn resolve<'a>(server: &'a TestServer, person: &Person, url: &str) -> TestRequest<'a> {
    let reference = json!({ "sourceType": "direct_url", "sourceRef": url });
    server.post("/api/v1/sources/resolve").by(person).json(reference)
}

every_database! {
    async fn mirrors_an_artifact_like_one_of_the_catalogue(server: TestServer) {
        let operator = server.register("operator").await;
        let created = server.post("/api/v1/fleet/servers").by(&operator).json(json!({ "name": "survival" }));
        let server_id = created.expect(201).await["id"].clone();
        let jar = bukkit_jar("Tools", "1.0.0");
        server.internet.serve(JAR_URL, 200, jar.clone());

        let reader = token(&server, &operator, &["artifact:read"]).await;
        let reference = json!({ "sourceType": "direct_url", "sourceRef": JAR_URL, "serverId": server_id });
        let resolved = server.post("/api/v1/sources/resolve").bearer(&reader).json(reference).expect(201).await;
        let id = resolved["id"].as_str().unwrap();
        let expected = json!({
            "id": id,
            "source_type": "direct_url",
            "source_ref": JAR_URL,
            "file_name": "Tools-1.0.0.jar",
            "size_bytes": jar.len(),
            "sha256": sha256_hex(&jar),
            "download_url": format!("/api/v1/sources/{id}/download"),
        });
        assert_eq!(resolved.to_string(), expected.to_string());
        assert_eq!(server.get(&format!("/api/v1/sources/{id}")).bearer(&reader).expect(200).await, expected);
        let rows: Vec<Value> = server.state.db.fetch_all(sql("select server_id from external_sources")).await.unwrap();
        assert_eq!(rows, [json!({ "server_id": server_id })]);

        let answer = server.get(&format!("/api/v1/sources/{id}/download")).bearer(&reader).send().await;
        assert_eq!((answer.status.as_u16(), &answer.body[..]), (200, &jar[..]));
        let size = jar.len().to_string();
        for (name, value) in [
            ("content-type", "application/java-archive"),
            ("content-length", &size),
            ("x-artifact-size", &size),
            ("x-artifact-sha256", &sha256_hex(&jar)),
            ("content-disposition", "attachment; filename=\"Tools-1.0.0.jar\""),
        ] {
            assert_eq!(answer.header(name), Some(value));
        }
        // The mirror outlives its server, and is deleted after a day.
        let path = format!("/api/v1/fleet/servers/{}", server_id.as_str().unwrap());
        server.delete(&path).by(&operator).expect(204).await;
        let read = || server.get(&format!("/api/v1/sources/{id}")).by(&operator);
        read().expect(200).await;
        server.clock.set(server.state.now().plus_days(1));
        read().expect_error(404, "source_not_found").await;
        resolve(&server, &operator, JAR_URL).expect(201).await;
        assert_eq!(server.storage.count(), 1);
    }
}

#[tokio::test]
async fn an_account_mirrors_only_so_much_in_a_day() {
    let server = TestServer::with(&[]).await;
    let (operator, other) = (server.register("operator").await, server.register("other").await);
    server.internet.serve(JAR_URL, 200, bukkit_jar("Tools", "1.0.0"));
    resolve(&server, &operator, JAR_URL).expect(201).await;
    let grown = sql("update external_sources set size_bytes = ?").bind(1_073_741_824_i64);
    server.state.db.execute(grown).await.unwrap();
    resolve(&server, &operator, JAR_URL).expect_error(507, "mirror_quota_exceeded").await;
    resolve(&server, &other, JAR_URL).expect(201).await;
}

#[tokio::test]
async fn checks_a_mirrored_jar_like_an_upload() {
    let server = TestServer::with(&[]).await;
    let operator = server.register("operator").await;
    server.internet.serve(JAR_URL, 200, fabric_jar());
    resolve(&server, &operator, JAR_URL).expect_error(422, "wrong_artifact_kind").await;
    assert_eq!(server.storage.count(), 0);
    let reference = json!({ "sourceType": "direct_url", "sourceRef": JAR_URL, "kind": "mod_server" });
    server.post("/api/v1/sources/resolve").by(&operator).json(reference).expect(201).await;
}

#[tokio::test]
async fn blames_a_source_that_does_not_answer() {
    let server = TestServer::with(&[]).await;
    let operator = server.register("operator").await;
    let silent = resolve(&server, &operator, JAR_URL).expect_error(400, "source_unreachable").await;
    assert_eq!(silent["details"], json!({ "reason": "connection refused" }));
    server.internet.serve(JAR_URL, 404, "");
    let gone = resolve(&server, &operator, JAR_URL).expect_error(400, "source_unreachable").await;
    assert_eq!((&gone["message"], &gone["details"]), (&json!("That source answered 404."), &json!({ "status": 404 })));
}

#[tokio::test]
async fn fetches_nothing_private_by_address_by_name_or_by_redirect() {
    let server = TestServer::with(&[]).await;
    let operator = server.register("operator").await;
    let metadata = "https://169.254.169.254/latest/meta-data/";
    let jar = bukkit_jar("Tools", "1.0.0");
    server.internet.serve(metadata, 200, jar.clone());
    server.internet.serve("https://evil.example.com/a.jar", 200, jar.clone());
    server.internet.resolve_to("evil.example.com", &["93.184.216.34", "10.0.0.1"]);
    server.internet.redirect("https://moved.example.com/a.jar", metadata);
    server.internet.redirect("https://named.example.com/a.jar", "https://evil.example.com/a.jar");
    server.internet.redirect("https://plain.example.com/a.jar", "http://example.com/a.jar");
    for url in [
        metadata,
        "https://evil.example.com/a.jar",
        "https://moved.example.com/a.jar",
        "https://named.example.com/a.jar",
        "https://plain.example.com/a.jar",
        "https://user:pw@example.com/a.jar",
        "file:///etc/passwd",
    ] {
        resolve(&server, &operator, url).expect_error(400, "unsafe_source_url").await;
    }
    assert_eq!(server.storage.count(), 0);

    server.internet.redirect("https://cdn.example.com/a.jar", "/files/a.jar");
    server.internet.serve("https://cdn.example.com/files/a.jar", 200, jar);
    resolve(&server, &operator, "https://cdn.example.com/a.jar").expect(201).await;
}

#[tokio::test]
async fn asks_for_a_reader_and_a_server_of_its_own() {
    let server = TestServer::with(&[]).await;
    let (operator, stranger) = (server.register("operator").await, server.register("stranger").await);
    server.internet.serve(JAR_URL, 200, bukkit_jar("Tools", "1.0.0"));
    server.post("/api/v1/sources/resolve").json(json!({})).expect_error(401, "unauthorized").await;
    let writer = token(&server, &operator, &["artifact:write"]).await;
    server.get("/api/v1/sources/x").bearer(&writer).expect_error(403, "missing_scope").await;
    server.get("/api/v1/sources/x").by(&operator).expect_error(404, "source_not_found").await;
    server.get("/api/v1/sources/x/download").by(&operator).expect_error(404, "source_not_found").await;

    let theirs = server.post("/api/v1/fleet/servers").by(&stranger).json(json!({ "name": "theirs" })).expect(201).await;
    for server_id in [theirs["id"].clone(), json!("nope")] {
        let reference = json!({ "sourceType": "direct_url", "sourceRef": JAR_URL, "serverId": server_id });
        let request = server.post("/api/v1/sources/resolve").by(&operator).json(reference);
        request.expect_error(404, "server_not_found").await;
    }
    let wrong = json!({ "sourceType": "ftp", "sourceRef": " " });
    let error = server.post("/api/v1/sources/resolve").by(&operator).json(wrong).expect_error(400, "validation_failed");
    assert_eq!(error.await["details"]["issues"].as_array().unwrap().len(), 2);
}
