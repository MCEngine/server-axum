//! Tests of `central::mcbackpack`, as `MCBackpackCentral` of the plugin calls it.

use futures_util::future::join_all;
use serde::Deserialize;
use serde_json::{Value, json};
use server_axum::db::sql;

use crate::support::database::every_database;
use crate::support::server::{TestRequest, TestServer};

const BACKPACK: &str = "aaaaaaaa-2222-3333-4444-555555555555";
const OWNER: &str = "11111111-2222-3333-4444-555555555555";
const STRANGER: &str = "99999999-2222-3333-4444-555555555555";
const SERVER_A: &str = "aaaaaaaa-0000-0000-0000-000000000001";
const SERVER_B: &str = "bbbbbbbb-0000-0000-0000-000000000002";
const BACKPACKS: &str = "/api/mcbackpack/backpacks";

fn path(route: &str) -> String {
    format!("{BACKPACKS}/{BACKPACK}{route}")
}

fn owner(uuid: &str) -> Value {
    json!({ "accountType": "player", "accountUuid": uuid })
}

async fn create(server: &TestServer, id: &str, owner: Option<&str>) {
    let mut body = json!({ "uuid": id, "texture": "tex", "size": 9 });
    if let Some(owner) = owner {
        body["accountType"] = json!("player");
        body["accountUuid"] = json!(owner);
    }
    server.post(BACKPACKS).with_master_key().json(body).expect(204).await;
}

async fn read(server: &TestServer) -> Value {
    server.get(&path("")).with_master_key().expect(200).await
}

async fn put(server: &TestServer, route: &str, body: Value) {
    server.put(&path(route)).with_master_key().json(body).expect(204).await;
}

fn lock<'a>(server: &'a TestServer, by: &str) -> TestRequest<'a> {
    server.post(&path("/lock")).with_master_key().json(json!({ "server_id": by, "stale_seconds": 30 }))
}

fn store<'a>(server: &'a TestServer, by: &str, contents: Value, is_released: bool) -> TestRequest<'a> {
    let body = json!({ "contents": contents, "server_id": by, "release": is_released });
    server.put(&path("/contents")).with_master_key().json(body)
}

async fn opens_with(server: &TestServer, password: &str) -> bool {
    let request = server.post(&path("/password/verify")).with_master_key().json(json!({ "rawPassword": password }));
    request.expect(200).await["valid"].as_bool().unwrap()
}

async fn remove_password(server: &TestServer, body: Value) -> bool {
    let request = server.delete(&path("/password")).with_master_key().json(body);
    request.expect(200).await["success"].as_bool().unwrap()
}

#[derive(Deserialize)]
struct Count {
    n: i64,
}

async fn accounts(server: &TestServer) -> i64 {
    server.state.db.fetch_one::<Count>(sql("select count(*) as n from universe_accounts")).await.unwrap().n
}

every_database! {
    async fn a_backpack_keeps_what_was_stored(server: TestServer) {
        create(&server, &BACKPACK.to_uppercase(), Some(OWNER)).await;
        let expected = json!({
            "uuid": BACKPACK, "textureValue": "tex", "hasPassword": false, "size": 9,
            "contents": null, "accountType": "player", "accountUuid": OWNER,
        });
        assert_eq!(read(&server).await.to_string(), expected.to_string());

        let contents = "A".repeat(100_000);
        lock(&server, SERVER_A).expect(200).await;
        store(&server, SERVER_A, json!(contents), false).expect(204).await;
        put(&server, "/texture", json!({ "texture": "new" })).await;
        // Sent again, as after an answer that got lost: nothing is emptied.
        create(&server, BACKPACK, Some(STRANGER)).await;
        let stored = read(&server).await;
        assert_eq!(stored["contents"], contents);
        assert_eq!(stored["textureValue"], "new");
        assert_eq!(stored["accountUuid"], OWNER);
        store(&server, SERVER_A, Value::Null, false).expect(204).await;
        assert_eq!(read(&server).await["contents"], Value::Null);
    }

    async fn one_server_at_a_time_opens_a_backpack(server: TestServer) {
        lock(&server, SERVER_A).expect_error(404, "backpack_not_found").await;
        create(&server, BACKPACK, Some(OWNER)).await;
        let answers = join_all([SERVER_A, SERVER_B, STRANGER].map(|by| lock(&server, by).send())).await;
        assert_eq!(answers.iter().filter(|answer| answer.status == 200).count(), 1);
        for by in [SERVER_A, SERVER_B, STRANGER] {
            server.delete(&path("/lock")).with_master_key().json(json!({ "server_id": by })).expect(204).await;
        }

        let opened = lock(&server, SERVER_A).expect(200).await;
        assert_eq!(opened["backpack"], read(&server).await);
        lock(&server, SERVER_A).expect(200).await;
        lock(&server, SERVER_B).expect_error(409, "backpack_locked").await;
        store(&server, SERVER_B, json!("Qg=="), false).expect_error(409, "lock_lost").await;
        store(&server, SERVER_A, json!("QQ=="), true).expect(204).await;
        // The lock ended with that write, so it stores nothing more.
        store(&server, SERVER_A, json!("eA=="), true).expect_error(409, "lock_lost").await;
        assert_eq!(lock(&server, SERVER_B).expect(200).await["backpack"]["contents"], "QQ==");
    }

    async fn only_the_holder_of_the_lock_deletes_a_backpack(server: TestServer) {
        let delete = |by: &str| server.delete(&path("")).with_master_key().json(json!({ "server_id": by }));
        delete(SERVER_A).expect_error(404, "backpack_not_found").await;
        create(&server, BACKPACK, Some(OWNER)).await;
        delete(SERVER_A).expect_error(409, "lock_lost").await;
        lock(&server, SERVER_A).expect(200).await;
        delete(SERVER_B).expect_error(409, "lock_lost").await;
        delete(SERVER_A).expect(204).await;
        server.get(&path("")).with_master_key().expect_error(404, "backpack_not_found").await;
    }

    async fn a_server_that_stalls_loses_a_backpack(server: TestServer) {
        create(&server, BACKPACK, Some(OWNER)).await;
        let renew = |by: &str| {
            server.post(&path("/lock")).with_master_key().json(json!({ "server_id": by, "renew": true }))
        };
        renew(SERVER_A).expect_error(409, "lock_lost").await;
        lock(&server, SERVER_A).expect(200).await;
        server.clock.set(server.state.now().plus_seconds(20));
        renew(SERVER_A).expect(200).await;
        server.clock.set(server.state.now().plus_seconds(20));
        lock(&server, SERVER_B).expect_error(409, "backpack_locked").await;
        server.clock.set(server.state.now().plus_seconds(20));
        lock(&server, SERVER_B).expect(200).await;
        renew(SERVER_A).expect_error(409, "lock_lost").await;
        store(&server, SERVER_A, json!("QQ=="), true).expect_error(409, "lock_lost").await;
        assert_eq!(read(&server).await["contents"], Value::Null);
    }

    async fn an_unowned_backpack_is_claimed_once(server: TestServer) {
        create(&server, BACKPACK, None).await;
        assert_eq!(read(&server).await["accountUuid"], Value::Null);
        assert_eq!(accounts(&server).await, 0);

        let claim = |uuid| server.put(&path("/owner")).with_master_key().json(owner(uuid)).expect(200);
        let claims = join_all([OWNER, STRANGER].map(claim)).await;
        assert_eq!(claims.iter().filter(|answer| answer["claimed"] == true).count(), 1);
        let won = if claims[0]["claimed"] == true { OWNER } else { STRANGER };
        assert_eq!(read(&server).await["accountUuid"], won);
        assert_eq!(claim(won).await, json!({ "claimed": false }));
        assert_eq!(accounts(&server).await, 1);
    }

    async fn the_backpacks_of_an_account_are_listed_oldest_first(server: TestServer) {
        let list = format!("/api/mcbackpack/accounts/player/{OWNER}/backpacks");
        assert_eq!(server.get(&list).with_master_key().expect(200).await, json!({ "backpacks": [] }));
        let ids = ["c", "b", "a"].map(|letter| BACKPACK.replacen('a', letter, 1));
        for (day, id) in ids.iter().enumerate() {
            server.clock.set(server.state.now().plus_days(i64::from(day > 0)));
            create(&server, id, Some(OWNER)).await;
        }
        create(&server, STRANGER, Some(STRANGER)).await;

        let listed = async |query: &str| -> Vec<String> {
            let answer = server.get(&format!("{list}{query}")).with_master_key().expect(200).await;
            let found = answer["backpacks"].as_array().unwrap().iter();
            found.map(|backpack| backpack["uuid"].as_str().unwrap().to_owned()).collect()
        };
        assert_eq!(listed("").await, ids);
        assert_eq!(listed("?limit=2147483647").await, ids);
        assert_eq!(listed("?limit=2").await, ids[..2]);
        server.get(&format!("{list}?limit=0")).with_master_key().expect_error(400, "validation_failed").await;
    }

    async fn a_password_is_hashed_and_never_answered(server: TestServer) {
        create(&server, BACKPACK, None).await;
        assert!(opens_with(&server, "anything").await);
        assert!(remove_password(&server, json!({ "rawPassword": "anything" })).await);

        put(&server, "/password", json!({ "rawPassword": "secret" })).await;
        let shown = read(&server).await;
        assert_eq!(shown["hasPassword"], true);
        #[derive(Deserialize)]
        struct Stored {
            password_hash: String,
        }
        let query = sql("select password_hash from mcbackpack_backpacks");
        let stored: Stored = server.state.db.fetch_one(query).await.unwrap();
        assert!(stored.password_hash.starts_with("scrypt$"));
        assert!(!shown.to_string().contains("scrypt"));

        assert!(opens_with(&server, "secret").await);
        assert!(!opens_with(&server, "Secret").await);
        assert!(!remove_password(&server, json!({ "rawPassword": "Secret" })).await);
        assert_eq!(read(&server).await["hasPassword"], true);
        assert!(remove_password(&server, json!({ "rawPassword": "secret" })).await);
        assert_eq!(read(&server).await["hasPassword"], false);

        put(&server, "/password", json!({ "rawPassword": "secret" })).await;
        assert!(remove_password(&server, json!({ "force": true })).await);
        assert_eq!(read(&server).await["hasPassword"], false);
    }

    async fn an_unknown_backpack_is_not_found(server: TestServer) {
        server.get(&path("")).with_master_key().expect_error(404, "backpack_not_found").await;
        for (method, route, body) in [
            ("PUT", "/owner", owner(OWNER)),
            ("PUT", "/password", json!({ "rawPassword": "x" })),
            ("POST", "/password/verify", json!({ "rawPassword": "x" })),
            ("DELETE", "/password", json!({ "rawPassword": "x" })),
            ("DELETE", "/password", json!({ "force": true })),
            ("PUT", "/contents", json!({ "contents": "x", "server_id": SERVER_A })),
            ("PUT", "/texture", json!({ "texture": "x" })),
        ] {
            let request = server.request(method.parse().unwrap(), &path(route)).with_master_key();
            request.json(body).expect_error(404, "backpack_not_found").await;
        }
        assert_eq!(accounts(&server).await, 0);
    }
}

#[tokio::test]
async fn refuses_what_no_plugin_sends() {
    let server = TestServer::with(&[]).await;
    create(&server, BACKPACK, None).await;
    server.get(&format!("{BACKPACKS}/..%2Fx%3Fy")).with_master_key().expect_error(400, "invalid_uuid").await;
    for body in [
        json!({ "uuid": "x", "texture": "", "size": 9 }),
        json!({ "uuid": BACKPACK, "texture": "", "size": 0 }),
        json!({ "uuid": BACKPACK, "texture": "", "size": 9, "accountType": "player" }),
    ] {
        server.post(BACKPACKS).with_master_key().json(body).expect_error(400, "validation_failed").await;
    }
    // Neither a password nor `force`: this must not take a password off.
    for body in [json!({}), json!({ "force": false }), json!({ "rawPassword": null })] {
        let request = server.delete(&path("/password")).with_master_key().json(body);
        request.expect_error(400, "validation_failed").await;
    }
}

#[tokio::test]
async fn asks_for_a_key_with_its_scope() {
    let server = TestServer::with(&[]).await;
    create(&server, BACKPACK, None).await;
    server.get(&path("")).expect_error(401, "invalid_server_token").await;
    let other = server.issue_central_key("other", &["mcpass"]).await;
    server.get(&path("")).signed_by(&other).expect_error(403, "scope_denied").await;
    let own = server.issue_central_key("own", &["mcbackpack"]).await;
    server.get(&path("")).signed_by(&own).expect(200).await;
}
