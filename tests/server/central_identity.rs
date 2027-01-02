//! Tests of the MCIdentity routes under `/v1`.

use futures_util::future::join_all;
use serde_json::{Value, json};

use crate::support::database::every_database;
use crate::support::server::TestServer;

const PLAYER: &str = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";
const OTHER: &str = "66666666-7777-8888-9999-000000000000";

fn stats() -> Value {
    json!({
        "statPoints": 0, "energy": 100, "health": 20, "food": 20, "strength": 1, "defense": 2, "wisdom": 3,
        "luck": 4, "agility": 5, "resilience": 6,
    })
}

async fn get(server: &TestServer, path: &str) -> Value {
    server.get(path).with_master_key().expect(200).await
}

async fn put(server: &TestServer, path: &str, body: Value) {
    server.put(path).with_master_key().json(body).expect(204).await;
}

async fn post(server: &TestServer, path: &str, body: Value) {
    server.post(path).with_master_key().json(body).expect(204).await;
}

async fn add_profession(server: &TestServer, code: &str, name: &str) {
    post(server, "/v1/professions", json!({ "systemCode": code, "displayName": name })).await;
}

const KEY: &str = "12121212-3434-5656-7878-909090909090";

async fn create_key(server: &TestServer, key: &str, stats: Value) {
    post(server, "/v1/keys", json!({ "keyUuid": key.to_uppercase(), "stats": stats })).await;
}

/// A player who wears a new key with these stats.
async fn create_player(server: &TestServer, stats: Value) {
    create_key(server, KEY, stats).await;
    post(server, &format!("/v1/players/{PLAYER}/key"), json!({ "keyUuid": KEY })).await;
}

#[tokio::test]
async fn leaves_the_health_probe_of_the_plugins_open() {
    TestServer::with(&[]).await.get("/health").expect(200).await;
}

#[tokio::test]
async fn refuses_what_no_client_sends() {
    let server = TestServer::with(&[]).await;
    let get = |path: String| server.get(&path).with_master_key();
    get("/v1/players/not-a-uuid/stats".into()).expect_error(400, "invalid_uuid").await;
    let error = get(format!("/v1/players/{PLAYER}/stats/charm")).expect_error(400, "unknown_stat").await;
    assert_eq!(error["message"], "No stat named charm.");
    get(format!("/v1/players/{PLAYER}/stats/statPoints")).expect_error(400, "unknown_stat").await;

    let long_code = format!("/v1/players/{PLAYER}/professions/{}/progress", "c".repeat(65));
    let error = get(long_code).expect_error(400, "validation_failed").await;
    let issues = json!([{ "path": "", "message": "String must contain at most 64 character(s)" }]);
    assert_eq!(error["details"]["issues"], issues);

    let mut half = stats();
    half.as_object_mut().unwrap().shift_remove("luck");
    let body = json!({ "keyUuid": KEY, "stats": half });
    let error = server.post("/v1/keys").with_master_key().json(body).expect_error(400, "validation_failed").await;
    assert_eq!(error["details"]["issues"], json!([{ "path": "stats.luck", "message": "Required" }]));

    let long_rune = json!({ "runeCode": "r".repeat(256) });
    let rune = format!("/v1/identities/{PLAYER}/runes/0");
    server.put(&rune).with_master_key().json(long_rune).expect_error(400, "validation_failed").await;
    // Null clears a slot, a missing field does not.
    server.put(&rune).with_master_key().json(json!({})).expect_error(400, "validation_failed").await;
    let slot = server.put(&format!("/v1/identities/{PLAYER}/runes/x")).with_master_key();
    slot.json(json!({ "runeCode": "fire" })).expect_error(400, "invalid_number").await;
}

#[tokio::test]
async fn no_longer_serves_the_identity_session_base_slot_and_log_routes() {
    let server = TestServer::with(&[]).await;
    for path in ["/v1/identities", "/v1/logs"] {
        server.post(path).with_master_key().json(json!({})).expect_error(404, "route_not_found").await;
    }
    for rest in ["session", "base-slots"] {
        let path = format!("/v1/players/{PLAYER}/{rest}");
        server.get(&path).with_master_key().expect_error(404, "route_not_found").await;
    }
}

every_database! {
    async fn registers_a_profession_once_and_keeps_the_first_name(server: TestServer) {
        add_profession(&server, "warrior", "Warrior").await;
        add_profession(&server, "warrior", "Renamed").await;
        add_profession(&server, "archer", "Archer").await;
        assert_eq!(get(&server, "/v1/professions").await, json!([
            { "systemCode": "archer", "displayName": "Archer" },
            { "systemCode": "warrior", "displayName": "Warrior" },
        ]));
    }

    async fn creates_a_key_once_and_reads_the_stats_of_its_wearer(server: TestServer) {
        create_player(&server, stats()).await;
        let mut lucky = stats();
        lucky["luck"] = json!(99);
        create_key(&server, KEY, lucky).await;
        let path = format!("/v1/players/{PLAYER}/stats");
        assert_eq!(get(&server, &path).await.to_string(), stats().to_string());
        assert_eq!(get(&server, &format!("{path}/luck")).await, json!({ "value": 4 }));
    }

    async fn lets_one_player_wear_one_key(server: TestServer) {
        let path = |player: &str| format!("/v1/players/{player}/key");
        let wear = |player: &str, key: &str| {
            server.post(&path(player)).with_master_key().json(json!({ "keyUuid": key }))
        };
        server.get(&path(PLAYER)).with_master_key().expect_error(404, "key_not_worn").await;
        wear(PLAYER, KEY).expect_error(404, "key_not_found").await;
        create_player(&server, stats()).await;
        assert_eq!(get(&server, &path(PLAYER)).await, json!({ "keyUuid": KEY }));
        wear(OTHER, KEY).expect_error(409, "key_not_free").await;
        create_key(&server, OTHER, stats()).await;
        wear(PLAYER, OTHER).expect_error(409, "key_not_free").await;

        let off = server.delete(&path(PLAYER)).with_master_key().expect(200).await;
        assert_eq!(off, json!({ "keyUuid": KEY }));
        server.delete(&path(PLAYER)).with_master_key().expect_error(404, "key_not_worn").await;
        let stats_path = format!("/v1/players/{PLAYER}/stats");
        server.get(&stats_path).with_master_key().expect_error(404, "player_not_found").await;
        wear(OTHER, KEY).expect(204).await;
    }

    async fn keeps_drop_on_death_off_until_it_is_set(server: TestServer) {
        let path = "/v1/options/drop-on-death";
        assert_eq!(get(&server, path).await, json!({ "enabled": false }));
        for enabled in [true, true, false] {
            put(&server, path, json!({ "enabled": enabled })).await;
            assert_eq!(get(&server, path).await, json!({ "enabled": enabled }));
        }
    }

    async fn answers_404_for_a_player_that_does_not_exist(server: TestServer) {
        let path = format!("/v1/players/{OTHER}/stats");
        server.get(&path).with_master_key().expect_error(404, "player_not_found").await;
        server.get(&format!("{path}/luck")).with_master_key().expect_error(404, "player_not_found").await;
        server.put(&path).with_master_key().json(stats()).expect_error(404, "player_not_found").await;
        let add = server.post(&format!("{path}/luck/add")).with_master_key();
        add.json(json!({ "amount": 1 })).expect_error(404, "player_not_found").await;
    }

    async fn updates_the_stats_and_counts_every_addition(server: TestServer) {
        create_player(&server, stats()).await;
        let path = format!("/v1/players/{PLAYER}/stats");
        let mut richer = stats();
        richer["statPoints"] = json!(200);
        richer["luck"] = json!(10);
        put(&server, &path, richer.clone()).await;
        let add_path = format!("{path}/luck/add");
        join_all((0..8).map(|_| post(&server, &add_path, json!({ "amount": 5 })))).await;
        richer["luck"] = json!(50);
        assert_eq!(get(&server, &path).await, richer);
    }

    async fn changes_several_stats_or_none(server: TestServer) {
        let path = format!("/v1/players/{PLAYER}/stats");
        let change = |changes: Value| {
            server.post(&format!("{path}/change")).with_master_key().json(json!({ "changes": changes }))
        };
        change(json!({ "luck": 1 })).expect_error(404, "player_not_found").await;
        create_player(&server, stats()).await;
        change(json!({ "charm": 1 })).expect_error(400, "unknown_stat").await;
        change(json!({ "statPoints": 3 })).expect(200).await;
        // Eight clicks at once spend the three points three times.
        let spend = |_| change(json!({ "statPoints": -1, "strength": 1 })).send();
        let answers = join_all((0..8).map(spend)).await;
        assert_eq!(answers.iter().filter(|answer| answer.status == 200).count(), 3);
        assert_eq!(answers.iter().filter(|answer| answer.status == 409).count(), 5);
        change(json!({ "strength": 1, "luck": -5 })).expect_error(409, "not_enough").await;
        let mut spent = stats();
        spent["strength"] = json!(4);
        assert_eq!(get(&server, &path).await, spent);
    }

    async fn wears_one_registered_profession_at_a_time(server: TestServer) {
        let path = format!("/v1/players/{PLAYER}/profession");
        server.get(&path).with_master_key().expect_error(404, "profession_not_worn").await;
        for code in ["warrior", "player"] {
            add_profession(&server, code, code).await;
            put(&server, &path, json!({ "professionCode": code })).await;
            assert_eq!(get(&server, &path).await, json!({ "professionCode": code }));
        }
        let unknown = server.put(&path).with_master_key().json(json!({ "professionCode": "nobody" }));
        let error = unknown.expect_error(422, "unknown_profession").await;
        assert_eq!(error["message"], "No profession nobody is registered.");
    }

    async fn keeps_level_and_exp_per_profession(server: TestServer) {
        let path = |player: &str, code: &str| format!("/v1/players/{player}/professions/{code}/progress");
        let (warrior, player) = (path(PLAYER, "warrior"), path(PLAYER, "war%20mage"));
        server.get(&warrior).with_master_key().expect_error(404, "progress_not_found").await;
        put(&server, &warrior, json!({ "level": 3, "exp": 40 })).await;
        put(&server, &player, json!({ "level": 1, "exp": 7 })).await;
        put(&server, &warrior, json!({ "level": 4, "exp": 0 })).await;
        assert_eq!(get(&server, &warrior).await, json!({ "level": 4, "exp": 0 }));
        assert_eq!(get(&server, &player).await, json!({ "level": 1, "exp": 7 }));
        server.get(&path(OTHER, "warrior")).with_master_key().expect_error(404, "progress_not_found").await;

        let over = |expected: Value| {
            let body = json!({ "level": 5, "exp": 1, "expected": expected });
            server.put(&warrior).with_master_key().json(body)
        };
        over(json!({ "level": 3, "exp": 40 })).expect_error(409, "progress_changed").await;
        over(json!({ "level": 4, "exp": 0 })).expect(204).await;
        assert_eq!(get(&server, &warrior).await, json!({ "level": 5, "exp": 1 }));
    }

    async fn keeps_the_wear_history_and_its_play_time(server: TestServer) {
        let wear = |code: Value| json!({ "playerUuid": PLAYER, "professionCode": code, "cause": "SELF" });
        let send = |body: Value| server.post("/v1/profession-wears").with_master_key().json(body);
        assert_eq!(send(wear(json!("warrior"))).expect(200).await, json!({ "changed": true }));
        assert_eq!(send(wear(json!("warrior"))).expect(200).await, json!({ "changed": false }));
        post(&server, "/v1/profession-wears/time", json!({ "playerUuid": PLAYER, "seconds": 60 })).await;
        assert_eq!(send(wear(Value::Null)).expect(200).await, json!({ "changed": true }));

        let total = json!([{ "professionCode": "warrior", "wearers": 1, "times": 1, "playedSeconds": 60 }]);
        assert_eq!(get(&server, "/v1/profession-wears/totals").await, total);
        assert_eq!(get(&server, &format!("/v1/profession-wears/totals?player={PLAYER}")).await, total);
        let wears = get(&server, "/v1/profession-wears?profession=warrior").await;
        assert_eq!(wears[0]["removedCause"], json!("SELF"));
        assert_eq!(wears[0]["playedSeconds"], json!(60));
    }

    async fn keeps_the_skill_catalogue_and_the_slots_of_a_player(server: TestServer) {
        for name in ["Old", "Dash"] {
            post(&server, "/v1/skills", json!({ "systemCode": "dash", "displayName": name, "item": "FEATHER" })).await;
        }
        let dash = json!([{ "systemCode": "dash", "displayName": "Dash", "item": "FEATHER" }]);
        assert_eq!(get(&server, "/v1/skills").await, dash);

        let path = format!("/v1/identities/{PLAYER}/skills");
        // A whole serialized item is far longer than a code.
        let item = "rO0ABXNy".repeat(10_000);
        for (slot, skill) in [(10, json!("leap")), (2, json!(item)), (0, json!("dash"))] {
            put(&server, &format!("{path}/{slot}"), json!({ "skillItem": skill })).await;
        }
        let slots = json!({ "0": "dash", "2": item, "10": "leap" });
        assert_eq!(get(&server, &path).await.to_string(), slots.to_string());
        put(&server, &format!("{path}/2"), json!({ "skillItem": null })).await;
        assert_eq!(get(&server, &path).await, json!({ "0": "dash", "10": "leap" }));
        assert_eq!(get(&server, &format!("/v1/identities/{OTHER}/skills")).await, json!({}));
    }

    async fn fills_only_an_empty_slot_when_asked_to(server: TestServer) {
        for has_stats in [true, false] {
            if has_stats {
                create_player(&server, stats()).await;
            }
            let player = if has_stats { PLAYER } else { OTHER };
            let path = format!("/v1/identities/{player}/runes");
            let equip = |slot: usize, rune: String| {
                let body = json!({ "runeCode": rune, "expect_empty": true });
                server.put(&format!("{path}/{slot}")).with_master_key().json(body)
            };
            let answers = join_all((0..8).map(|n| equip(0, format!("rune_{n}")).send())).await;
            assert_eq!(answers.iter().filter(|answer| answer.status == 204).count(), 1);
            let worn = get(&server, &path).await["0"].as_str().unwrap().to_owned();
            equip(0, "other".into()).expect_error(409, "slot_taken").await;
            equip(1, worn).expect_error(409, "already_equipped").await;
            if has_stats {
                let answers = join_all((1..8).map(|slot| equip(slot, "fire".into()).send())).await;
                assert_eq!(answers.iter().filter(|answer| answer.status == 204).count(), 1);
            }
        }
    }

    async fn a_skill_is_never_in_two_slots(server: TestServer) {
        for player in [PLAYER, OTHER] {
            if player == PLAYER {
                create_player(&server, stats()).await;
            }
            let path = format!("/v1/identities/{player}/skills");
            // The same skill, whose item has another text each time.
            let equip = |slot: usize, item: String, code: &str, expect_empty: bool| {
                let body = json!({ "skillItem": item, "skill_code": code, "expect_empty": expect_empty });
                server.put(&format!("{path}/{slot}")).with_master_key().json(body)
            };
            let answers = join_all((0..8).map(|n| equip(n, format!("item {n}"), "dash", true).send())).await;
            assert_eq!(answers.iter().filter(|answer| answer.status == 204).count(), 1);
            for refused in answers.iter().filter(|answer| answer.status != 204) {
                assert_eq!((refused.status.as_u16(), &refused.json()["error"]["code"]), (409, &json!("already_equipped")));
            }
            for expect_empty in [true, false] {
                let again = equip(9, "item 9".into(), "dash", expect_empty);
                again.expect_error(409, "already_equipped").await;
            }
            // Its own slot may get a new item of it, and an empty one another skill.
            let worn = answers.iter().position(|answer| answer.status == 204).unwrap();
            equip(worn, "newer".into(), "dash", false).expect(204).await;
            equip(9, "leap".into(), "leap", true).expect(204).await;
            equip(9, "slam".into(), "slam", true).expect_error(409, "slot_taken").await;
            let slots = get(&server, &path).await;
            assert_eq!((slots.as_object().unwrap().len(), &slots[worn.to_string()]), (2, &json!("newer")));
        }
    }

    async fn keeps_runes_in_the_same_shape(server: TestServer) {
        post(&server, "/v1/runes", json!({ "systemCode": "fire", "displayName": "Fire" })).await;
        let path = format!("/v1/identities/{PLAYER}/runes");
        for rune in ["ice", "fire"] {
            put(&server, &format!("{path}/1"), json!({ "runeCode": rune })).await;
        }
        assert_eq!(get(&server, &path).await, json!({ "1": "fire" }));
        let runes = json!([{ "systemCode": "fire", "displayName": "Fire", "item": null }]);
        assert_eq!(get(&server, "/v1/runes").await, runes);
        assert_eq!(get(&server, "/v1/skills").await, json!([]));
        server.delete("/v1/runes/fire").with_master_key().expect(204).await;
        server.delete("/v1/runes/fire").with_master_key().expect_error(404, "rune_not_found").await;
        assert_eq!(get(&server, &path).await, json!({}));
        assert_eq!(get(&server, "/v1/runes").await, json!([]));
    }

    async fn saves_the_skin_and_the_aura_apart(server: TestServer) {
        let path = format!("/v1/identities/{PLAYER}/cosmetics");
        assert_eq!(get(&server, &path).await, json!({ "skin": null, "aura": null }));
        tokio::join!(put(&server, &path, json!({ "skin": "knight" })), put(&server, &path, json!({ "aura": "flame" })));
        assert_eq!(get(&server, &path).await, json!({ "skin": "knight", "aura": "flame" }));
        put(&server, &path, json!({ "skin": null })).await;
        assert_eq!(get(&server, &path).await, json!({ "skin": null, "aura": "flame" }));
        put(&server, &path, json!({})).await;
        assert_eq!(get(&server, &path).await, json!({ "skin": null, "aura": "flame" }));
    }
}
