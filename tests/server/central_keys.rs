//! The guard of the central routes, and the keys it accepts.

use serde_json::{Value, json};
use server_axum::cli::CentralKeyCommand;
use server_axum::db::sql;
use server_axum::modules::central::keys::{ApiKeyService, KeyMaterial};

use crate::support::database::every_database;
use crate::support::server::TestServer;

/// Every family answers this path with 404, after its guard.
const REALM: &str = "/api/mcrealm/unknown";

#[tokio::test]
async fn guards_every_family_and_needs_no_master_key() {
    let families = [
        "/v1",
        "/api/economy",
        "/api/mcagents",
        "/api/mcmembership",
        "/api/mcagents-chat",
        "/api/mcpackage",
        "/api/mclog",
        "/api/mcstory",
        "/api/mcmultiverse",
        "/api/mcrealm",
        "/api/mcpass",
        "/api/mcbackpack",
        "/api/mcachievement",
        "/api/mcparty",
        "/api/mcquest",
        "/api/mclibs",
    ];
    // Each family costs two of the 30 refusals a caller has in a minute, so one server takes only so many.
    for some in families.chunks(10) {
        let server = TestServer::with(&[]).await;
        for family in some {
            let path = format!("{family}/unknown");
            server.get(&path).expect_error(401, "invalid_server_token").await;
            server.get(&path).bearer("wrong-key-of-length").expect_error(401, "invalid_server_token").await;
            server.get(&path).with_master_key().expect_error(404, "route_not_found").await;
        }
    }
    let server = TestServer::with(&[("MCCENTRAL_SERVER_API_KEY", "")]).await;
    server.get(REALM).with_master_key().expect_error(401, "invalid_server_token").await;
    let key = server.issue_central_key("lobby-1", &["mcrealm"]).await;
    server.get(REALM).signed_by(&key).expect_error(404, "route_not_found").await;
}

#[tokio::test]
async fn reads_a_body_only_for_a_key_in_force() {
    let server = TestServer::with(&[]).await;
    let broken = || server.post("/api/mclog/logs").bytes("application/json", "{\"unterminated\":");
    broken().expect_error(401, "invalid_server_token").await;
    let key = server.issue_central_key("lobby-1", &["mclog"]).await;
    broken().signed_by(&key).expect_error(400, "malformed_json").await;
    server.service::<ApiKeyService>().revoke("lobby-1").await.unwrap();
    broken().signed_by(&key).expect_error(401, "invalid_server_token").await;
}

every_database! {
    async fn stores_the_public_key_and_no_secret(server: TestServer) {
        let key = server.issue_central_key("lobby-1", &["*"]).await;
        let row: Value = server.state.db.fetch_one(sql("select * from central_api_keys")).await.unwrap();
        let material = KeyMaterial::parse(&key).unwrap();
        assert_eq!(row["id"], material.id);
        assert!(!row.to_string().contains(key.split('.').nth(1).unwrap()));
        let again = server.service::<ApiKeyService>().issue("lobby-1", &["*".to_owned()]).await.unwrap();
        assert!(again.is_none());
    }

    async fn accepts_a_signature_once_until_its_key_is_revoked(server: TestServer) {
        let key = server.issue_central_key("lobby-1", &["mcrealm", "mcpass"]).await;
        server.get(REALM).signed_by(&key).expect_error(404, "route_not_found").await;
        let listed = server.service::<ApiKeyService>().list().await.unwrap();
        assert_eq!(listed[0].scopes, ["mcrealm", "mcpass"]);
        assert_eq!(listed[0].last_used_at.unwrap().to_string(), "2026-01-01T00:00:00.000Z");

        let denied = server.get("/api/mclog/unknown").signed_by(&key).expect_error(403, "scope_denied").await;
        assert_eq!(denied["message"], "This key is not scoped to mclog.");
        assert_eq!(denied["details"], json!({ "scope": "mclog" }));

        let keys = server.service::<ApiKeyService>();
        assert!(keys.revoke("lobby-1").await.unwrap());
        assert!(!keys.revoke("lobby-1").await.unwrap());
        server.get(REALM).signed_by(&key).expect_error(401, "invalid_server_token").await;
    }
}

#[tokio::test]
async fn refuses_a_replay_a_stale_request_and_a_changed_one() {
    let server = TestServer::with(&[]).await;
    let key = server.issue_central_key("lobby-1", &["mcrealm"]).await;
    let body = json!({ "world_name": "arena" });
    let header = server.put(REALM).json(body.clone()).signature(&key);

    let changed = server.put(REALM).json(json!({ "world_name": "stolen" })).header("authorization", &header);
    changed.expect_error(401, "invalid_server_token").await;
    let elsewhere = server.put("/api/mcrealm/unknown?x=1").json(body.clone()).header("authorization", &header);
    elsewhere.expect_error(401, "invalid_server_token").await;

    // A refused request did not use the nonce up.
    let send = || server.put(REALM).json(body.clone()).header("authorization", &header);
    send().expect_error(404, "route_not_found").await;
    send().expect_error(401, "invalid_server_token").await;

    let late = server.get(REALM).signature(&key);
    server.clock.set(server.state.now().plus_seconds(61));
    server.get(REALM).header("authorization", &late).expect_error(401, "invalid_server_token").await;
}

#[tokio::test]
async fn checks_the_signature_against_the_declared_hash_of_an_upload() {
    let server = TestServer::with(&[]).await;
    let key = server.issue_central_key("lobby-1", &["mcrealm"]).await;
    let bundle = || server.put(REALM).bytes("application/zip", "PK...");
    let header = bundle().signature(&key);
    let digest = server_axum::util::digest::sha256_hex("PK...");
    let send = |digest: &str| bundle().header("authorization", &header).header("x-mcc-content-sha256", digest);
    send(&"0".repeat(64)).expect_error(401, "invalid_server_token").await;
    send(&digest).expect_error(404, "route_not_found").await;
}

#[tokio::test]
async fn limits_the_costly_routes_of_each_key_and_no_save() {
    let server = TestServer::with(&[("MCCENTRAL_RATE_LIMIT_PER_MINUTE", "2")]).await;
    let ask = "/api/mcagents/ask_global";
    for path in [ask, "/api/mclog/logs/search"] {
        server.post(path).with_master_key().expect(400).await;
    }
    // A slash at the end is the same route.
    let limited = server.post("/api/mcagents/ask_global/").with_master_key().send().await;
    assert_eq!(limited.status.as_u16(), 429);
    assert_eq!(limited.header("retry-after"), Some("60"));
    let key = server.issue_central_key("lobby-1", &["*"]).await;
    server.post(ask).signed_by(&key).expect(400).await;
    for _ in 0..5 {
        server.get(REALM).with_master_key().expect(404).await;
    }
}

#[tokio::test]
async fn limits_wrong_keys_and_leaves_right_ones_alone() {
    let server = TestServer::with(&[]).await;
    let guess = || server.get(REALM).bearer("a-wrong-key");
    for _ in 0..30 {
        guess().expect(401).await;
    }
    guess().expect_error(429, "rate_limited").await;
    server.get(REALM).with_master_key().expect(404).await;

    let (broken, good) =
        (server.issue_central_key("broken", &["*"]).await, server.issue_central_key("good", &["*"]).await);
    for _ in 0..31 {
        let elsewhere = server.get("/elsewhere").signature(&broken);
        server.get(REALM).header("authorization", &elsewhere).send().await;
    }
    server.get(REALM).signed_by(&broken).expect_error(429, "rate_limited").await;
    server.get(REALM).signed_by(&good).expect(404).await;
}

#[tokio::test]
async fn asks_for_a_new_signature_after_a_restart() {
    let server = TestServer::with(&[]).await;
    let key = server.issue_central_key("lobby-1", &["*"]).await;
    server.clock.set(server.state.now().plus_seconds(-2));
    let early = server.get(REALM).signature(&key);
    let answer = server.get(REALM).header("authorization", &early).send().await;
    assert_eq!((answer.status.as_u16(), answer.header("retry-after")), (429, Some("2")));
}

#[tokio::test]
async fn the_command_creates_lists_and_revokes() {
    let server = TestServer::with(&[]).await;
    let run = async |arguments: &[&str]| {
        let arguments: Vec<_> = arguments.iter().map(|&argument| argument.to_owned()).collect();
        CentralKeyCommand::parse(&arguments).unwrap().run(&server.service()).await
    };
    assert_eq!(run(&["list"]).await.unwrap(), ["No keys."]);
    let created = run(&["create", "lobby-1", "mcrealm"]).await.unwrap();
    assert_eq!(created[0], "Created lobby-1 (mcrealm). Copy the key now, it is not shown again:");
    let id = KeyMaterial::parse(&created[1]).unwrap().id;
    assert_eq!(run(&["list"]).await.unwrap(), [format!("lobby-1\t{id}\tmcrealm\tactive\tlast used never")]);
    assert_eq!(run(&["create", "lobby-1", "*"]).await.unwrap_err(), "A key named lobby-1 already exists.");
    assert_eq!(run(&["revoke", "lobby-1"]).await.unwrap(), ["Revoked lobby-1."]);
    assert_eq!(run(&["revoke", "lobby-1"]).await.unwrap_err(), "No active key is named lobby-1.");
    assert!(run(&["list"]).await.unwrap()[0].contains("\trevoked 2026-01-01T00:00:00.000Z\t"));
}
