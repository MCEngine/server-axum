//! Tests of `central::mcpass`, as `MCPassCentralServer` of the plugin calls it.

use futures_util::future::join_all;
use serde_json::{Value, json};

use crate::support::database::every_database;
use crate::support::server::TestServer;

const PLAYER: &str = "11111111-2222-3333-4444-555555555555";
const DEFINITIONS: &str = "/api/mcpass/definitions";

fn passes() -> String {
    format!("/api/mcpass/accounts/player/{PLAYER}/passes")
}

async fn grant(server: &TestServer, id: &str) -> String {
    let body = json!({ "mcpassId": id, "accountType": "player", "accountUuid": PLAYER });
    server.post(&passes()).with_master_key().json(body).expect(204).await;
    format!("{}/{id}", passes())
}

async fn read(server: &TestServer, path: &str) -> Value {
    server.get(path).with_master_key().expect(200).await
}

async fn put(server: &TestServer, path: &str, body: Value) {
    server.put(path).with_master_key().json(body).expect(204).await;
}

/// The ids of the active passes of the player.
async fn active(server: &TestServer) -> Vec<String> {
    let owned = read(server, &passes()).await;
    let active = owned.as_array().unwrap().iter().filter(|pass| pass["active"] == true);
    active.map(|pass| pass["mcpassId"].as_str().unwrap().to_owned()).collect()
}

every_database! {
    async fn a_pass_is_granted_once_and_keeps_its_progress(server: TestServer) {
        assert_eq!(read(&server, &passes()).await, json!([]));
        let vip = grant(&server, "vip").await;
        put(&server, &format!("{vip}/points"), json!({ "points": 5 })).await;
        grant(&server, "gold pass").await;
        grant(&server, "vip").await;

        let owned = read(&server, &passes()).await;
        let id = owned[0]["id"].clone();
        assert!(id.is_i64());
        let expected = json!({
            "id": id, "accountType": "player", "accountUuid": PLAYER, "mcpassId": "vip",
            "active": false, "points": 5, "timeEnd": null, "level": 0,
        });
        assert_eq!(owned[0].to_string(), expected.to_string());
        assert_eq!(owned.as_array().unwrap().len(), 2);
        assert_eq!(read(&server, &vip).await, expected);
        assert_eq!(read(&server, &format!("{}/gold%20pass", passes())).await["mcpassId"], "gold pass");
    }

    async fn one_pass_at_a_time_is_active(server: TestServer) {
        let path = format!("{}/active", passes());
        server.delete(&path).with_master_key().expect(204).await;
        for id in ["a", "b", "c", "d"] {
            grant(&server, id).await;
        }
        server.get(&path).with_master_key().expect_error(404, "no_active_pass").await;
        put(&server, &path, json!({ "mcpassId": "a" })).await;
        put(&server, &path, json!({ "mcpassId": "b" })).await;
        assert_eq!(read(&server, &path).await["mcpassId"], "b");

        // A pass the account does not have changes nothing.
        let unknown = server.put(&path).with_master_key().json(json!({ "mcpassId": "x" }));
        unknown.expect_error(404, "pass_not_found").await;
        assert_eq!(active(&server).await, ["b"]);

        join_all(["a", "b", "c", "d"].map(|id| put(&server, &path, json!({ "mcpassId": id })))).await;
        assert_eq!(active(&server).await.len(), 1);
        server.delete(&path).with_master_key().expect(204).await;
        assert!(active(&server).await.is_empty());
    }

    async fn points_never_leave_their_range(server: TestServer) {
        let path = format!("{}/points", grant(&server, "vip").await);
        let vip = path.trim_end_matches("/points");
        for (amount, points) in [(7, 7), (-3, 4), (-9, 0), (i32::MAX, i32::MAX), (1, i32::MAX), (i32::MIN, 0)] {
            server.post(&path).with_master_key().json(json!({ "amount": amount })).expect(204).await;
            assert_eq!(read(&server, vip).await["points"], points);
        }
        join_all((0..5).map(|_| async {
            server.post(&path).with_master_key().json(json!({ "amount": 2 })).expect(204).await;
        }))
        .await;
        assert_eq!(read(&server, vip).await["points"], 10);
    }

    async fn an_end_is_set_and_cleared(server: TestServer) {
        let vip = grant(&server, "vip").await;
        let path = format!("{vip}/time-end");
        put(&server, &path, json!({ "timeEnd": "2027-01-01T00:00:00Z" })).await;
        assert_eq!(read(&server, &vip).await["timeEnd"], "2027-01-01T00:00:00.000Z");
        put(&server, &path, json!({ "timeEnd": null })).await;
        assert_eq!(read(&server, &vip).await["timeEnd"], Value::Null);
    }

    async fn a_level_moves_only_from_the_expected_one(server: TestServer) {
        let vip = grant(&server, "vip").await;
        let path = format!("{vip}/level");
        let step = |from: i64| {
            server.post(&path).with_master_key().json(json!({ "expected": from, "level": from + 1 })).send()
        };
        let mut answers: Vec<_> = join_all((0..4).map(|_| step(0))).await.iter().map(|a| a.status.as_u16()).collect();
        answers.sort_unstable();
        assert_eq!(answers, [204, 409, 409, 409]);
        assert_eq!(step(0).await.json()["error"]["code"], "level_changed");
        assert_eq!(read(&server, &vip).await["level"], 1);
        // The same level again is no change, and still what was asked for.
        server.post(&path).with_master_key().json(json!({ "expected": 1, "level": 1 })).expect(204).await;
    }

    async fn a_definition_holds_its_texture_price_and_pages(server: TestServer) {
        assert_eq!(read(&server, DEFINITIONS).await, json!([]));
        let vip = format!("{DEFINITIONS}/vip");
        put(&server, &vip, json!({ "headTexture": "tex" })).await;
        let price = json!({ "currency": "star", "levelCost": i64::MAX, "maxLevel": 50 });
        put(&server, &format!("{vip}/currency"), price).await;
        put(&server, &format!("{vip}/name"), json!({ "name": "Gold VIP" })).await;
        put(&server, &vip, json!({ "headTexture": "new" })).await;
        put(&server, &format!("{DEFINITIONS}/a%20pass"), json!({ "headTexture": "" })).await;

        let expected = json!({
            "id": "vip", "headTexture": "new", "currency": "star", "levelCost": i64::MAX, "maxLevel": 50,
            "name": "Gold VIP",
        });
        assert_eq!(read(&server, &vip).await.to_string(), expected.to_string());
        let new = json!({ "id": "a pass", "headTexture": "", "currency": "", "levelCost": 0, "maxLevel": 0, "name": "" });
        assert_eq!(read(&server, DEFINITIONS).await, json!([new, expected]));

        assert_eq!(read(&server, &format!("{vip}/items/pages")).await, json!({ "pages": 0 }));
        let long = "A".repeat(100_000);
        put(&server, &format!("{vip}/items/3"), json!({ "contents": "abc" })).await;
        put(&server, &format!("{vip}/items/3"), json!({ "contents": long })).await;
        assert_eq!(read(&server, &format!("{vip}/items/3")).await, json!({ "contents": long }));
        assert_eq!(read(&server, &format!("{vip}/items/pages")).await, json!({ "pages": 3 }));
    }

    async fn a_reward_is_unlocked_once_and_handed_out_once(server: TestServer) {
        put(&server, &format!("{DEFINITIONS}/vip"), json!({ "headTexture": "" })).await;
        let vip = grant(&server, "vip").await;
        let reward = format!("{vip}/rewards/2/44");
        let claims = join_all((0..4).map(|_| server.post(&reward).with_master_key().json(json!({})).send())).await;
        assert_eq!(claims.iter().filter(|answer| answer.json()["changed"] == true).count(), 1);
        assert_eq!(read(&server, &format!("{vip}/rewards")).await, json!([{ "page": 2, "slot": 44, "collected": false }]));

        for (collected, changed) in [(true, true), (true, false), (false, true), (true, true)] {
            let request = server.put(&reward).with_master_key().json(json!({ "collected": collected }));
            assert_eq!(request.expect(200).await, json!({ "changed": changed }));
        }
        server.delete(&reward).with_master_key().expect(204).await;
        assert_eq!(read(&server, &format!("{vip}/rewards")).await, json!([]));
    }

    async fn points_are_taken_only_when_there_are_enough(server: TestServer) {
        let vip = grant(&server, "vip").await;
        put(&server, &format!("{vip}/points"), json!({ "points": 1500 })).await;
        for changed in [true, false] {
            let request = server.post(&format!("{vip}/points/take")).with_master_key().json(json!({ "points": 1000 }));
            assert_eq!(request.expect(200).await, json!({ "changed": changed }));
        }
        assert_eq!(read(&server, &vip).await["points"], 500);
    }

    async fn progress_adds_up_for_each_pass(server: TestServer) {
        let progress = format!("{}/progress", grant(&server, "vip").await);
        for amounts in [json!({ "kill:zombie": 3, "walk_chunks": 1 }), json!({ "kill:zombie": 4 })] {
            server.post(&progress).with_master_key().json(json!({ "amounts": amounts })).expect(204).await;
        }
        assert_eq!(read(&server, &progress).await, json!({ "kill:zombie": 7, "walk_chunks": 1 }));
        for amounts in [json!({ "kill:zombie": 0 }), json!({ "": 1 }), json!([1]), json!({ "a": "b" })] {
            let request = server.post(&progress).with_master_key().json(json!({ "amounts": amounts }));
            request.expect_error(400, "invalid_progress").await;
        }
        let other = format!("{}/progress", grant(&server, "gold").await);
        assert_eq!(read(&server, &other).await, json!({}));
    }

    async fn a_pass_is_deleted_with_everything_about_it(server: TestServer) {
        let vip = format!("{DEFINITIONS}/vip");
        put(&server, &vip, json!({ "headTexture": "" })).await;
        server.get(&format!("{vip}/season")).with_master_key().expect_error(404, "pass_season_not_found").await;
        let season = json!({ "startsAt": 1_700_000_000_000_i64, "endsAt": null, "cost": "points:1000" });
        put(&server, &format!("{vip}/season"), season.clone()).await;
        assert_eq!(read(&server, &format!("{vip}/season")).await, season);
        put(&server, &format!("{vip}/costs/1/12"), json!({ "cost": "points:5" })).await;
        put(&server, &format!("{vip}/costs/1/12"), json!({ "cost": "item:iron_ingot:22" })).await;
        put(&server, &format!("{vip}/costs/1/13"), json!({ "cost": "" })).await;
        server.delete(&format!("{vip}/costs/1/13")).with_master_key().expect(204).await;
        let costs = json!([{ "page": 1, "slot": 12, "cost": "item:iron_ingot:22" }]);
        assert_eq!(read(&server, &format!("{vip}/costs")).await, costs);
        put(&server, &format!("{vip}/items/1"), json!({ "contents": "abc" })).await;
        let owned = grant(&server, "vip").await;
        server.post(&format!("{owned}/rewards/1/12")).with_master_key().json(json!({})).expect(200).await;
        grant(&server, "gold").await;

        server.delete(&vip).with_master_key().expect(204).await;
        server.delete(&vip).with_master_key().expect_error(404, "pass_definition_not_found").await;
        assert_eq!(read(&server, &format!("{vip}/costs")).await, json!([]));
        assert_eq!(read(&server, &format!("{vip}/items/pages")).await, json!({ "pages": 0 }));
        assert_eq!(read(&server, &format!("{owned}/rewards")).await, json!([]));
        assert_eq!(read(&server, &passes()).await.as_array().unwrap().len(), 1);
        let gone = server.put(&format!("{vip}/season")).with_master_key().json(season);
        gone.expect_error(404, "pass_definition_not_found").await;
    }

    async fn what_is_unknown_is_not_found(server: TestServer) {
        let pass = format!("{}/vip", passes());
        server.get(&pass).with_master_key().expect_error(404, "pass_not_found").await;
        for (method, route, body) in [
            ("POST", "points", json!({ "amount": 1 })),
            ("PUT", "points", json!({ "points": 1 })),
            ("PUT", "time-end", json!({ "timeEnd": null })),
            ("POST", "level", json!({ "expected": 0, "level": 1 })),
        ] {
            let request = server.request(method.parse().unwrap(), &format!("{pass}/{route}"));
            request.with_master_key().json(body).expect_error(404, "pass_not_found").await;
        }
        let vip = format!("{DEFINITIONS}/vip");
        server.get(&vip).with_master_key().expect_error(404, "pass_definition_not_found").await;
        server.get(&format!("{vip}/items/1")).with_master_key().expect_error(404, "pass_page_not_found").await;
        for (route, body) in [
            ("currency", json!({ "currency": "", "levelCost": 0, "maxLevel": 0 })),
            ("items/1", json!({ "contents": "" })),
            ("name", json!({ "name": "x" })),
        ] {
            let request = server.put(&format!("{vip}/{route}")).with_master_key().json(body);
            request.expect_error(404, "pass_definition_not_found").await;
        }
    }
}

#[tokio::test]
async fn refuses_what_no_plugin_sends() {
    let server = TestServer::with(&[]).await;
    let vip = grant(&server, "vip").await;
    server.get(&passes().replace("player", "Player")).with_master_key().expect_error(400, "invalid_account_type").await;
    server.get(&passes().replace(PLAYER, "x")).with_master_key().expect_error(400, "invalid_uuid").await;
    for body in [json!({}), json!({ "mcpassId": "" }), json!({ "mcpassId": "active" })] {
        server.post(&passes()).with_master_key().json(body).expect_error(400, "validation_failed").await;
    }
    let too_long = format!("{DEFINITIONS}/{}", "a".repeat(256));
    let request = server.put(&too_long).with_master_key().json(json!({ "headTexture": "" }));
    request.expect_error(400, "invalid_pass_id").await;
    for (route, body) in [
        ("points", json!({ "points": -1 })),
        ("points", json!({ "points": 2_147_483_648_i64 })),
        ("time-end", json!({})),
        ("time-end", json!({ "timeEnd": "tomorrow" })),
    ] {
        let request = server.put(&format!("{vip}/{route}")).with_master_key().json(body);
        request.expect_error(400, "validation_failed").await;
    }
}

#[tokio::test]
async fn asks_for_a_key_with_its_scope() {
    let server = TestServer::with(&[]).await;
    server.get(DEFINITIONS).expect_error(401, "invalid_server_token").await;
    let other = server.issue_central_key("other", &["mcbackpack"]).await;
    server.get(DEFINITIONS).signed_by(&other).expect_error(403, "scope_denied").await;
    let own = server.issue_central_key("own", &["mcpass"]).await;
    server.get(DEFINITIONS).signed_by(&own).expect(200).await;
}
