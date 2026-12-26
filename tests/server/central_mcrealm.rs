//! Tests of `central::mcrealm`: realms, instances and the bundles of their worlds.

use std::io;

use axum::body::Body;
use axum::http::Request;
use bytes::Bytes;
use futures_util::future::join_all;
use futures_util::{StreamExt, stream};
use serde_json::{Value, json};
use server_axum::app::app;
use server_axum::util::digest::sha256_hex;
use tower::ServiceExt;

use crate::support::database::every_database;
use crate::support::server::{Answer, SECRET, TestRequest, TestServer};

const BASE: &str = "/api/mcrealm";
const PLAYER: &str = "11111111-2222-3333-4444-555555555555";
const REALM_A: &str = "aaaaaaaa-1111-0000-0000-000000000001";
const REALM_B: &str = "bbbbbbbb-2222-0000-0000-000000000002";
const A: &str = "aaaaaaaa-0000-0000-0000-00000000000a";
const B: &str = "bbbbbbbb-0000-0000-0000-00000000000b";
const WORLD: &str = "cccccccc-3333-0000-0000-000000000003";
const WORLD_2: &str = "cccccccc-3333-0000-0000-000000000004";
const UNKNOWN: &str = "dddddddd-0000-0000-0000-000000000000";
const HASH_HEADER: &str = "x-mcc-content-sha256";
const ZIP: &[u8] = b"PK\x03\x04 a zipped world folder";
/// How many requests race in a test about a race.
const RACERS: usize = 8;

fn pages_of(realm: &str) -> String {
    format!("{BASE}/realms/{realm}/accounts/player/{PLAYER}")
}

/// The id of racer `n`.
fn id(n: usize) -> String {
    format!("eeeeeeee-0000-0000-0000-{n:012}")
}

async fn get(server: &TestServer, path: &str) -> Value {
    server.get(path).with_master_key().expect(200).await
}

fn put<'a>(server: &'a TestServer, path: &str, body: Value) -> TestRequest<'a> {
    server.put(path).with_master_key().json(body)
}

fn post<'a>(server: &'a TestServer, path: &str, body: Value) -> TestRequest<'a> {
    server.post(path).with_master_key().json(body)
}

async fn create_realm_types(server: &TestServer) {
    for (code, name) in [("global", "Global"), ("cyberpunk", "Cyberpunk")] {
        put(server, &format!("{BASE}/realm-types/{code}"), json!({ "display_name": name })).expect(200).await;
    }
}

async fn create_realm(server: &TestServer, id: &str, realm_type: &str, name: &str) -> Value {
    let realm = json!({ "id": id, "realm_type": realm_type, "realm_name": name, "display_name": name });
    post(server, &format!("{BASE}/realms"), realm).expect(201).await["realm"].clone()
}

async fn create_world(server: &TestServer, id: &str, name: &str) {
    put(server, &format!("{BASE}/worlds/{id}"), json!({ "world_name": name })).expect(200).await;
}

fn assign<'a>(server: &'a TestServer, universe: &str, world: &str, name: &str) -> TestRequest<'a> {
    put(server, &format!("{BASE}/universes/{universe}/worlds/{world}"), json!({ "world_name": name }))
}

fn missing<'a>(server: &'a TestServer, path: &str) -> TestRequest<'a> {
    server.get(path).with_master_key()
}

fn text(value: &Value) -> String {
    value.as_str().expect("a text").to_owned()
}

async fn register(server: &TestServer, id: &str, name: &str, max_worlds: usize) -> Value {
    let instance =
        json!({ "name": name, "host": format!("{name}.example.net"), "port": 25565, "max_worlds": max_worlds });
    put(server, &format!("{BASE}/instances/{id}"), instance).expect(200).await["instance"].clone()
}

fn lease<'a>(server: &'a TestServer, world: &str, instance: &str) -> TestRequest<'a> {
    post(server, &format!("{BASE}/worlds/{world}/lease"), json!({ "server_id": instance }))
}

async fn release(server: &TestServer, world: &str, instance: &str) -> Value {
    let request = server.delete(&format!("{BASE}/worlds/{world}/lease")).with_master_key();
    request.json(json!({ "server_id": instance })).expect(200).await["released"].clone()
}

async fn placement(server: &TestServer, world: &str) -> Value {
    get(server, &format!("{BASE}/worlds/{world}/placement")).await["placement"].clone()
}

/// Instance `A` takes the session of the player, which every save of the items needs.
async fn take_session(server: &TestServer) {
    let path = format!("{BASE}/accounts/player/{PLAYER}/session");
    post(server, &path, json!({ "server_id": A })).expect(200).await;
}

/// What a page write of `A` sends.
fn page(contents: &str) -> Value {
    json!({ "contents": contents, "session": { "server_id": A } })
}

/// Two worlds and two instances.
async fn create_network(server: &TestServer) {
    create_world(server, WORLD, "arena").await;
    create_world(server, WORLD_2, "farm").await;
    register(server, A, "lobby-1", 2).await;
    register(server, B, "lobby-2", 2).await;
}

fn count(answers: &[Answer], status: u16) -> usize {
    answers.iter().filter(|answer| answer.status == status).count()
}

every_database! {
    async fn keeps_realm_types_once_and_renames_them(server: TestServer) {
        create_realm_types(&server).await;
        let path = format!("{BASE}/realm-types/cyberpunk");
        let renamed = put(&server, &path, json!({ "display_name": "Cyber Punk" })).expect(200).await;
        assert_eq!(renamed["realm_type"]["system_code"], "cyberpunk");
        assert_eq!(renamed["realm_type"]["display_name"], "Cyber Punk");
        let types = get(&server, &format!("{BASE}/realm-types")).await;
        let codes: Vec<_> = types["realm_types"].as_array().unwrap().iter().map(|kind| &kind["system_code"]).collect();
        assert_eq!(codes, ["cyberpunk", "global"]);
    }

    async fn creates_realms_with_unique_names_and_a_known_type(server: TestServer) {
        create_realm_types(&server).await;
        let realm = create_realm(&server, REALM_A, "cyberpunk", "season_1").await;
        assert_eq!(realm["id"], REALM_A);
        assert_eq!(realm["realm_type"], "cyberpunk");
        assert_eq!(realm["realm_name"], "season_1");
        assert_eq!(realm["account_type"], Value::Null);

        let path = format!("{BASE}/realms");
        let body = |realm_type: &str, name: &str| json!({ "realm_type": realm_type, "realm_name": name, "display_name": "X" });
        post(&server, &path, body("cyberpunk", "season_1")).expect_error(409, "realm_name_taken").await;
        post(&server, &path, body("missing", "other")).expect_error(404, "realm_type_not_found").await;
        let same_id = json!({ "id": REALM_A, "realm_type": "global", "realm_name": "c", "display_name": "C" });
        post(&server, &path, same_id).expect_error(409, "realm_exists").await;

        let edit = |id: &str, body: Value| server.patch(&format!("{path}/{id}")).with_master_key().json(body);
        let edited = edit(REALM_A, json!({ "display_name": "First Season" })).expect(200).await;
        assert_eq!(edited["realm"]["display_name"], "First Season");
        create_realm(&server, REALM_B, "global", "b").await;
        edit(REALM_B, json!({ "realm_name": "season_1" })).expect_error(409, "realm_name_taken").await;
        edit(UNKNOWN, json!({ "realm_name": "z" })).expect_error(404, "realm_not_found").await;
    }

    async fn gives_a_personal_realm_an_owner_account(server: TestServer) {
        create_realm_types(&server).await;
        let home = json!({
            "realm_type": "global",
            "realm_name": "home",
            "display_name": "Home",
            "account_type": "player",
            "account_uuid": PLAYER,
        });
        let realm = post(&server, &format!("{BASE}/realms"), home).expect(201).await;
        assert_eq!(realm["realm"]["account_type"], "player");
        assert_eq!(realm["realm"]["account_uuid"], PLAYER);
    }

    async fn deletes_an_account_in_every_realm(server: TestServer) {
        create_realm_types(&server).await;
        create_realm(&server, REALM_A, "global", "a").await;
        create_realm(&server, REALM_B, "global", "b").await;
        let account = format!("{BASE}/accounts/player/{PLAYER}");
        let realms = format!("{account}/realms");
        assert_eq!(get(&server, &realms).await["realm_ids"], json!([]));
        post(&server, &format!("{account}/session"), json!({ "server_id": A })).expect(200).await;
        for path in [format!("{}/inventory/1", pages_of(REALM_A)), format!("{}/equipment", pages_of(REALM_B))] {
            let page = json!({ "contents": "aW52", "session": { "server_id": A } });
            put(&server, &path, page).expect(200).await;
        }
        assert_eq!(get(&server, &realms).await["realm_ids"].as_array().unwrap().len(), 2);
        server.delete(&account).with_master_key().json(json!({ "server_id": A })).expect(200).await;
        assert_eq!(get(&server, &realms).await["realm_ids"], json!([]));
    }

    async fn keeps_pages_apart_per_realm(server: TestServer) {
        create_realm_types(&server).await;
        create_realm(&server, REALM_A, "global", "a").await;
        create_realm(&server, REALM_B, "cyberpunk", "b").await;
        let (in_a, in_b) = (pages_of(REALM_A), pages_of(REALM_B));
        let missing = |path: String| server.get(&path).with_master_key();
        take_session(&server).await;

        put(&server, &format!("{in_a}/inventory/1"), page("YQ==")).expect(200).await;
        put(&server, &format!("{in_a}/equipment"), page("ZXE=")).expect(200).await;
        missing(format!("{in_b}/inventory/1")).expect_error(404, "page_not_found").await;
        missing(format!("{in_b}/equipment")).expect_error(404, "equipment_not_found").await;

        let snapshot = json!({ "inventory": [{ "page_number": 1, "contents": "Yg==" }], "session": { "server_id": A } });
        put(&server, &format!("{in_b}/snapshot"), snapshot).expect(200).await;
        assert_eq!(get(&server, &format!("{in_a}/inventory/1")).await["page"]["contents"], "YQ==");
        assert_eq!(get(&server, &format!("{in_b}/inventory/1")).await["page"]["contents"], "Yg==");
        missing(format!("{}/inventory/1", pages_of(UNKNOWN))).expect_error(404, "realm_not_found").await;
    }

    async fn puts_a_world_in_one_universe_and_never_deletes_a_realm(server: TestServer) {
        create_realm_types(&server).await;
        create_realm(&server, REALM_A, "global", "a").await;
        create_realm(&server, REALM_B, "global", "b").await;
        create_world(&server, WORLD, "realms/a/main/farm").await;
        create_world(&server, WORLD_2, "realms/b/main/farm").await;
        let universes = get(&server, &format!("{BASE}/universes")).await["universes"].clone();
        let (main_a, main_b) = (text(&universes[0]["id"]), text(&universes[1]["id"]));
        assert_eq!(universes[0]["realm_id"], REALM_A);
        assert_eq!(universes[1]["universe_name"], "main");

        let place = format!("{BASE}/worlds/{WORLD}/universe");
        missing(&server, &place).expect_error(404, "world_not_in_universe").await;
        missing(&server, &format!("{BASE}/worlds/{WORLD}/realm")).expect_error(404, "world_not_in_realm").await;
        assign(&server, &main_a, WORLD, "farm").expect(204).await;
        assign(&server, &main_b, WORLD, "farm").expect(204).await;
        assign(&server, &main_b, WORLD, "farm").expect(204).await;
        assert_eq!(get(&server, &format!("{BASE}/worlds/{WORLD}/realm")).await["realm"]["id"], REALM_B);
        assert_eq!(get(&server, &place).await, json!({ "universe": universes[1], "world_name": "farm" }));

        // One name in two universes is two worlds. In one universe it is one, whatever its case.
        assign(&server, &main_b, WORLD_2, "Farm").expect_error(409, "world_name_taken").await;
        assign(&server, &main_a, WORLD_2, "Farm").expect(204).await;
        let worlds = json!([
            { "world_id": WORLD, "universe_id": main_b, "realm_id": REALM_B, "world_name": "farm" },
            { "world_id": WORLD_2, "universe_id": main_a, "realm_id": REALM_A, "world_name": "Farm" },
        ]);
        let mut listed = get(&server, &format!("{BASE}/universe-worlds")).await["worlds"].clone();
        listed.as_array_mut().unwrap().sort_by_key(|world| text(&world["world_id"]));
        assert_eq!(listed, worlds);

        assign(&server, &main_a, UNKNOWN, "x").expect_error(404, "world_not_found").await;
        assign(&server, UNKNOWN, WORLD, "x").expect_error(404, "universe_not_found").await;
        for name in ["", "a/b", "..", ".a", "a.", "a b", &"a".repeat(65)] {
            assign(&server, &main_a, WORLD, name).expect_error(400, "validation_failed").await;
        }
        server.delete(&format!("{BASE}/realms/{REALM_B}")).with_master_key().expect(404).await;
    }

    async fn creates_and_deletes_the_universes_of_a_realm(server: TestServer) {
        create_realm_types(&server).await;
        create_realm(&server, REALM_A, "global", "a").await;
        create_realm(&server, REALM_B, "global", "b").await;
        let path = format!("{BASE}/realms/{REALM_A}/universes");
        let remove = |path: &str, id: &str| server.delete(&format!("{path}/{id}")).with_master_key();
        let created = post(&server, &path, json!({ "id": A, "universe_name": "Skies" })).expect(201).await;
        assert_eq!(created["universe"]["realm_id"], REALM_A);
        assert_eq!(created["universe"]["universe_name"], "Skies");
        let create = |path: &str, body: Value| post(&server, path, body);
        create(&path, json!({ "universe_name": "skies" })).expect_error(409, "universe_name_taken").await;
        create(&path, json!({ "id": A, "universe_name": "x" })).expect_error(409, "universe_exists").await;
        create(&path, json!({ "universe_name": "a/b" })).expect_error(400, "validation_failed").await;
        let other = format!("{BASE}/realms/{REALM_B}/universes");
        create(&other, json!({ "id": B, "universe_name": "skies" })).expect(201).await;
        create(&format!("{BASE}/realms/{UNKNOWN}/universes"), json!({ "universe_name": "x" }))
            .expect_error(404, "realm_not_found").await;

        create_world(&server, WORLD, "realms/a/skies/farm").await;
        assign(&server, A, WORLD, "farm").expect(204).await;
        remove(&path, A).expect_error(409, "universe_not_empty").await;
        remove(&other, A).expect_error(404, "universe_not_found").await;
        assign(&server, B, WORLD, "farm").expect(204).await;
        remove(&path, A).expect(204).await;
        remove(&path, A).expect_error(404, "universe_not_found").await;
        let universes = get(&server, &format!("{BASE}/universes")).await["universes"].clone();
        assert_eq!(universes.as_array().unwrap().len(), 3);
        remove(&path, &text(&universes[0]["id"])).expect_error(409, "universe_is_main").await;
    }

    async fn gives_a_name_in_a_universe_to_one_of_the_worlds_that_ask_at_once(server: TestServer) {
        create_realm_types(&server).await;
        create_realm(&server, REALM_A, "global", "a").await;
        let main = text(&get(&server, &format!("{BASE}/universes")).await["universes"][0]["id"]);
        for n in 0..RACERS {
            create_world(&server, &id(n), &format!("realms/a/main/w{n}")).await;
        }
        let answers = join_all((0..RACERS).map(|n| assign(&server, &main, &id(n), "farm").send())).await;
        assert_eq!(answers.iter().filter(|answer| answer.status == 204).count(), 1);
        assert_eq!(answers.iter().filter(|answer| answer.status == 409).count(), RACERS - 1);

        // Many servers that put one world somewhere do not fail each other.
        let answers = join_all((0..RACERS).map(|n| assign(&server, &main, &id(0), &format!("n{n}")).send())).await;
        assert!(answers.iter().all(|answer| answer.status == 204));
    }

    async fn takes_a_path_of_folders_as_the_name_of_a_world(server: TestServer) {
        let folder = "realms/Season-1/main/farm.v2";
        create_world(&server, WORLD, folder).await;
        // A slash in a part of a path is sent as `%2F`. The case does not matter.
        let by_name = format!("{BASE}/worlds/by-name/realms%2Fseason-1%2FMAIN%2Ffarm.v2");
        let world = get(&server, &by_name).await["world"].clone();
        assert_eq!((&world["id"], &world["world_name"]), (&json!(WORLD), &json!(folder)));
        let save = |name: &str| put(&server, &format!("{BASE}/worlds/{WORLD_2}"), json!({ "world_name": name }));
        save(&folder.to_uppercase()).expect_error(409, "world_name_taken").await;
        for name in ["/a", "a/", "a//b", "a/../b", "..", "a/.b", "a\\b", "a/b c", "", &"a".repeat(256)] {
            save(name).expect_error(400, "validation_failed").await;
        }
        missing(&server, &format!("{BASE}/worlds/by-name/a%2F..%2Fb")).expect_error(400, "invalid_world_name").await;
        save(&format!("realms/{}", "a".repeat(248))).expect(200).await;
        let flat = server.put(&format!("/api/mcmultiverse/worlds/{WORLD_2}")).with_master_key();
        flat.json(json!({ "world_name": "a/b" })).expect_error(400, "validation_failed").await;
    }

    async fn tells_no_realms_apart_by_the_case_of_their_names(server: TestServer) {
        create_realm_types(&server).await;
        assert_eq!(create_realm(&server, REALM_A, "global", "Season").await["realm_name"], "Season");
        let same = json!({ "realm_type": "global", "realm_name": "season", "display_name": "s" });
        post(&server, &format!("{BASE}/realms"), same).expect_error(409, "realm_name_taken").await;
        // The refused realm left no universe behind.
        assert_eq!(get(&server, &format!("{BASE}/universes")).await["universes"].as_array().unwrap().len(), 1);
    }

    async fn shares_the_account_and_session_routes_with_mcmultiverse(server: TestServer) {
        let account = format!("accounts/player/{PLAYER}");
        server.put(&format!("{BASE}/{account}")).with_master_key().expect(201).await;
        let ask = |base: &str, id: &str| post(&server, &format!("{base}/{account}/session"), json!({ "server_id": id }));
        ask(BASE, A).expect(200).await;
        ask(BASE, B).expect(409).await;
        ask("/api/mcmultiverse", B).expect_error(409, "session_held").await;
    }

    async fn checks_access_to_a_realm_by_status_rules_and_membership(server: TestServer) {
        create_realm_types(&server).await;
        create_realm(&server, REALM_A, "global", "a").await;
        let realm = format!("{BASE}/realms/{REALM_A}");
        let access = format!("{realm}/access/player/{PLAYER}");
        let set_status = |id: &str, action: &str| server.post(&format!("{BASE}/realms/{id}/{action}")).with_master_key();
        assert_eq!(get(&server, &realm).await["realm"]["status"], "open");
        assert_eq!(get(&server, &access).await["access"], json!({ "allowed": true, "via": "open" }));

        let rules = json!({ "rules": [{ "rule": "require", "membership_type": "premium" }] });
        put(&server, &format!("{realm}/access/rules"), rules).expect(200).await;
        let placed = json!([{ "place_id": REALM_A, "rule": "require", "membership_type": "premium" }]);
        assert_eq!(get(&server, &format!("{BASE}/realm-access-rules")).await["access_rules"], placed);
        assert_eq!(get(&server, &access).await["access"]["reason"], "membership_required");
        let membership = format!("{BASE}/accounts/player/{PLAYER}/membership");
        put(&server, &membership, json!({ "membership_type": "premium" })).expect(200).await;
        assert_eq!(get(&server, &access).await["access"], json!({ "allowed": true, "via": "membership" }));

        assert_eq!(set_status(REALM_A, "close").expect(200).await["realm"]["status"], "closed");
        let refused = get(&server, &access).await;
        assert_eq!(refused["access"]["allowed"], false);
        assert_eq!(refused["access"]["reason"], "closed");
        take_session(&server).await;
        put(&server, &format!("{}/inventory/1", pages_of(REALM_A)), page("Yg==")).expect(200).await;
        set_status(REALM_A, "open").expect(200).await;
        assert_eq!(get(&server, &access).await["access"]["allowed"], true);
        set_status(REALM_B, "close").expect_error(404, "realm_not_found").await;
        let unknown = server.get(&format!("{BASE}/realms/{REALM_B}/access/rules")).with_master_key();
        unknown.expect_error(404, "realm_not_found").await;
    }

    async fn registers_beats_lists_and_deregisters_instances(server: TestServer) {
        let instance = json!({
            "server_id": A,
            "name": "lobby-1",
            "host": "lobby-1.example.net",
            "port": 25565,
            "max_worlds": 2,
            "heartbeat_at": "2026-01-01T00:00:00.000Z",
            "loaded_worlds": 0,
        });
        assert_eq!(register(&server, A, "lobby-1", 2).await, instance);
        let beat = |id: &str| server.post(&format!("{BASE}/instances/{id}/heartbeat")).with_master_key();
        assert_eq!(beat(A).expect(200).await, json!({ "heartbeat_at": "2026-01-01T00:00:00.000Z" }));
        beat(B).expect_error(404, "instance_not_found").await;
        let instances = format!("{BASE}/instances");
        assert_eq!(get(&server, &instances).await["instances"][0]["alive"], true);
        server.clock.set(server.state.now().plus_seconds(60));
        assert_eq!(get(&server, &instances).await["instances"][0]["alive"], false);

        // A network that ends takes its leases and tickets with it.
        create_world(&server, WORLD, "arena").await;
        beat(A).expect(200).await;
        lease(&server, WORLD, A).expect(200).await;
        let transfer = json!({ "account_type": "player", "account_uuid": PLAYER, "world_id": WORLD, "target_server_id": A });
        post(&server, &format!("{BASE}/transfers"), transfer).expect(201).await;
        let remove = || server.delete(&format!("{instances}/{A}")).with_master_key().expect(200);
        assert_eq!(remove().await, json!({ "deregistered": true }));
        assert_eq!(remove().await, json!({ "deregistered": false }));
        let left: Vec<Value> = server.state.db.fetch_all(server_axum::db::sql(
            "select world_id from mcrealm_world_leases union all select world_id from mcrealm_transfer_tickets",
        )).await.unwrap();
        assert_eq!(left, Vec::<Value>::new());

        let bad = json!({ "name": "x", "host": "bad host!", "port": 1, "max_worlds": 1 });
        put(&server, &format!("{instances}/{A}"), bad).expect_error(400, "validation_failed").await;
    }

    async fn hands_a_world_over_when_its_holder_stops_beating(server: TestServer) {
        create_network(&server).await;
        lease(&server, WORLD, A).expect(200).await;
        let renewed = lease(&server, WORLD, A).expect(200).await;
        assert_eq!(renewed["lease"], json!({ "server_id": A, "expires_at": "2026-01-01T00:00:30.000Z" }));
        let held = lease(&server, WORLD, B).expect_error(409, "lease_held").await;
        let holder = json!({
            "world_id": WORLD,
            "server_id": A,
            "host": "lobby-1.example.net",
            "port": 25565,
            "expires_at": "2026-01-01T00:00:30.000Z",
        });
        assert_eq!(held["details"]["holder"], holder);
        let loaded = placement(&server, WORLD).await;
        assert_eq!(loaded["state"], "loaded");
        assert_eq!(loaded["server_id"], A);

        let long = json!({ "server_id": A, "ttl_seconds": 600 });
        post(&server, &format!("{BASE}/worlds/{WORLD}/lease"), long).expect(200).await;
        server.clock.set(server.state.now().plus_seconds(20));
        server.post(&format!("{BASE}/instances/{B}/heartbeat")).with_master_key().expect(200).await;
        server.clock.set(server.state.now().plus_seconds(20));
        lease(&server, WORLD, B).expect(200).await;
        assert_eq!(placement(&server, WORLD).await["server_id"], B);
    }

    async fn renews_a_lease_only_while_no_other_instance_had_the_world(server: TestServer) {
        create_network(&server).await;
        let renew = |by: &str| {
            put(&server, &format!("{BASE}/worlds/{WORLD}/lease"), json!({ "server_id": by, "ttl_seconds": 30 }))
        };
        renew(A).expect_error(409, "lease_not_held").await;
        lease(&server, WORLD, A).expect(200).await;
        renew(B).expect_error(409, "lease_not_held").await;
        // It expired, but nobody took the world.
        server.clock.set(server.state.now().plus_seconds(31));
        let renewed = renew(A).expect(200).await;
        assert_eq!(renewed["lease"], json!({ "server_id": A, "expires_at": "2026-01-01T00:01:01.000Z" }));
        server.clock.set(server.state.now().plus_seconds(31));
        server.post(&format!("{BASE}/instances/{B}/heartbeat")).with_master_key().expect(200).await;
        lease(&server, WORLD, B).expect(200).await;
        assert_eq!(release(&server, WORLD, B).await, true);
        renew(A).expect_error(409, "lease_not_held").await;
    }

    async fn only_the_instance_that_has_a_world_loaded_writes_its_chests(server: TestServer) {
        create_network(&server).await;
        let chest = format!("{BASE}/worlds/{WORLD}/chests/1/2/3");
        let save = |by: Value| put(&server, &chest, json!({ "contents": "eA==", "server_id": by }));
        let delete = |by: &str| server.delete(&chest).with_master_key().json(json!({ "server_id": by }));
        save(Value::Null).expect(200).await; // Nobody has it loaded.
        save(json!(B)).expect_error(409, "world_leased_elsewhere").await;
        lease(&server, WORLD, A).expect(200).await;
        for by in [json!(B), Value::Null] {
            save(by).expect_error(409, "world_leased_elsewhere").await;
        }
        delete(B).expect_error(409, "world_leased_elsewhere").await;
        save(json!(A)).expect(200).await;
        assert_eq!(delete(A).expect(200).await, json!({ "deleted": true }));
        // A stopped without giving the world back.
        server.clock.set(server.state.now().plus_seconds(31));
        save(json!(A)).expect(200).await;
        server.post(&format!("{BASE}/instances/{B}/heartbeat")).with_master_key().expect(200).await;
        lease(&server, WORLD, B).expect(200).await;
        save(json!(B)).expect(200).await;
        // B gave it back. What A has of the world is older.
        assert_eq!(release(&server, WORLD, B).await, true);
        save(json!(A)).expect_error(409, "world_leased_elsewhere").await;
        delete(A).expect_error(409, "world_leased_elsewhere").await;
    }

    async fn refuses_a_lease_past_max_worlds_or_for_something_unknown(server: TestServer) {
        create_world(&server, WORLD, "arena").await;
        create_world(&server, WORLD_2, "farm").await;
        register(&server, A, "lobby-1", 1).await;
        lease(&server, WORLD, A).expect(200).await;
        lease(&server, WORLD_2, A).expect_error(409, "instance_full").await;
        assert_eq!(placement(&server, WORLD_2).await["state"], "unloaded");
        lease(&server, WORLD, A).expect(200).await;
        lease(&server, WORLD, B).expect_error(404, "instance_not_found").await;
        lease(&server, UNKNOWN, A).expect_error(404, "world_not_found").await;
        assert_eq!(release(&server, WORLD, B).await, false);
        assert_eq!(release(&server, WORLD, A).await, true);
        lease(&server, WORLD_2, A).expect(200).await;
    }

    async fn suggests_the_least_loaded_instance_for_a_world_nobody_has_loaded(server: TestServer) {
        create_network(&server).await;
        lease(&server, WORLD_2, A).expect(200).await;
        let suggested = placement(&server, WORLD).await;
        assert_eq!(suggested["state"], "unloaded");
        assert_eq!(suggested["suggested"]["server_id"], B);
    }

    async fn suggests_nothing_without_an_instance(server: TestServer) {
        create_world(&server, WORLD, "arena").await;
        assert_eq!(placement(&server, WORLD).await, json!({ "state": "unloaded", "suggested": null }));
    }

    async fn issues_a_ticket_that_only_its_instance_redeems_once_and_in_time(server: TestServer) {
        create_network(&server).await;
        let transfers = format!("{BASE}/transfers");
        let transfer = |target: &str| {
            json!({ "account_type": "player", "account_uuid": PLAYER, "world_id": WORLD, "target_server_id": target })
        };
        let redeem = |ticket: &Value, id: &str| {
            post(&server, &format!("{transfers}/consume"), json!({ "ticket": ticket, "server_id": id }))
        };
        let issued = post(&server, &transfers, transfer(B)).expect(201).await;
        assert_eq!(issued["transfer"]["expires_at"], "2026-01-01T00:00:30.000Z");
        let ticket = &issued["transfer"]["ticket"];
        redeem(ticket, A).expect_error(404, "ticket_invalid").await;
        let redeemed = json!({ "account_type": "player", "account_uuid": PLAYER, "world_id": WORLD });
        assert_eq!(redeem(ticket, B).expect(200).await["transfer"], redeemed);
        redeem(ticket, B).expect_error(404, "ticket_invalid").await;

        let late = post(&server, &transfers, transfer(B)).expect(201).await;
        server.clock.set(server.state.now().plus_seconds(31));
        redeem(&late["transfer"]["ticket"], B).expect_error(404, "ticket_invalid").await;
        post(&server, &transfers, transfer(UNKNOWN)).expect_error(404, "instance_not_found").await;
    }

    async fn gives_a_free_world_to_one_of_the_instances_that_ask_at_once(server: TestServer) {
        create_world(&server, WORLD, "arena").await;
        for n in 0..RACERS {
            register(&server, &id(n), &format!("lobby-{n}"), 1).await;
        }
        for _ in 0..3 {
            let answers = join_all((0..RACERS).map(|n| lease(&server, WORLD, &id(n)).send())).await;
            assert_eq!((count(&answers, 200), count(&answers, 409)), (1, RACERS - 1));
            // The next round races for a lease that has expired.
            server.clock.set(server.state.now().plus_seconds(29));
            join_all((0..RACERS).map(|n| {
                server.post(&format!("{BASE}/instances/{}/heartbeat", id(n))).with_master_key().expect(200)
            })).await;
            server.clock.set(server.state.now().plus_seconds(2));
        }
    }

    async fn never_gives_an_instance_more_than_max_worlds_at_once(server: TestServer) {
        register(&server, A, "lobby-1", 2).await;
        for n in 0..RACERS {
            create_world(&server, &id(n), &format!("world_{n}")).await;
        }
        let answers = join_all((0..RACERS).map(|n| lease(&server, &id(n), A).send())).await;
        assert_eq!((count(&answers, 200), count(&answers, 409)), (2, RACERS - 2));
        let instances = get(&server, &format!("{BASE}/instances")).await;
        assert_eq!(instances["instances"][0]["loaded_worlds"], 2);
    }

    async fn redeems_a_ticket_once_when_it_is_shown_many_times_at_once(server: TestServer) {
        create_network(&server).await;
        let transfer = json!({ "account_type": "player", "account_uuid": PLAYER, "world_id": WORLD, "target_server_id": B });
        let issue = |_| post(&server, &format!("{BASE}/transfers"), transfer.clone()).expect(201);
        let issued = join_all((0..RACERS).map(issue)).await;
        let shown = json!({ "ticket": issued[0]["transfer"]["ticket"], "server_id": B });
        let redeem = |_| post(&server, &format!("{BASE}/transfers/consume"), shown.clone()).send();
        let answers = join_all((0..RACERS).map(redeem)).await;
        assert_eq!((count(&answers, 200), count(&answers, 404)), (1, RACERS - 1));
    }

    async fn stores_a_bundle_and_replaces_the_one_before(server: TestServer) {
        create_network(&server).await;
        lease(&server, WORLD, A).expect(200).await;
        let info = format!("{BASE}/worlds/{WORLD}/bundle/info");
        server.get(&info).with_master_key().expect_error(404, "bundle_not_found").await;

        let stored = upload(&server, A, ZIP).expect(200).await;
        let bundle = json!({ "world_id": WORLD, "size_bytes": ZIP.len(), "sha256": sha256_hex(ZIP), "uploaded_by": A });
        assert_eq!(stored["bundle"], bundle);
        let shown = get(&server, &info).await;
        assert_eq!(shown["bundle"]["sha256"], sha256_hex(ZIP));
        assert_eq!(shown["bundle"]["size_bytes"], ZIP.len());
        assert_eq!(shown["bundle"]["updated_at"], "2026-01-01T00:00:00.000Z");
        let download = server.get(&format!("{BASE}/worlds/{WORLD}/bundle")).with_master_key().send().await;
        assert_eq!(download.body, ZIP);
        assert_eq!(download.header(HASH_HEADER), Some(sha256_hex(ZIP).as_str()));
        assert_eq!(download.header("content-type"), Some("application/zip"));
        assert_eq!(download.header("content-length"), Some(ZIP.len().to_string().as_str()));

        let next = b"PK\x03\x04 the world, later";
        upload(&server, A, next).expect(200).await;
        assert_eq!(server.storage.count(), 1);
        assert_eq!(get(&server, &info).await["bundle"]["sha256"], sha256_hex(next));
    }

    async fn keeps_one_of_the_bundles_that_are_uploaded_at_once(server: TestServer) {
        create_network(&server).await;
        lease(&server, WORLD, A).expect(200).await;
        let bodies: Vec<_> = (0..RACERS).map(|n| format!("PK{n}")).collect();
        join_all(bodies.iter().map(|body| upload(&server, A, body.as_bytes()).expect(200))).await;
        assert_eq!(server.storage.count(), 1);
        server.get(&format!("{BASE}/worlds/{WORLD}/bundle")).with_master_key().send().await;
    }

    async fn refuses_a_bundle_whose_lease_ended_during_the_upload(server: TestServer) {
        create_network(&server).await;
        lease(&server, WORLD, A).expect(200).await;
        let state = server.state.clone();
        let hand_over = async move {
            for (method, instance) in [("DELETE", A), ("POST", B)] {
                let request = Request::builder().method(method).uri(format!("{BASE}/worlds/{WORLD}/lease"));
                let request = request.header("authorization", format!("Bearer {SECRET}"));
                let request = request.header("content-type", "application/json");
                let body = json!({ "server_id": instance }).to_string();
                let request = request.header("content-length", body.len());
                let answer = app(state.clone()).oneshot(request.body(Body::from(body)).unwrap()).await.unwrap();
                assert_eq!(answer.status(), 200);
            }
            Ok::<_, io::Error>(Bytes::from_static(&ZIP[4..]))
        };
        let body = stream::iter([Ok(Bytes::from_static(&ZIP[..4]))]).chain(stream::once(hand_over));
        let request = Request::put(format!("{BASE}/worlds/{WORLD}/bundle/{A}"))
            .header("authorization", format!("Bearer {SECRET}"))
            .header("content-type", "application/zip")
            .header(HASH_HEADER, sha256_hex(ZIP))
            .body(Body::from_stream(body))
            .unwrap();
        let answer = app(server.state.clone()).oneshot(request).await.unwrap();
        assert_eq!(answer.status(), 409);
        assert_eq!(server.storage.count(), 0);
        assert_eq!(placement(&server, WORLD).await["server_id"], B);
    }
}

fn upload<'a>(server: &'a TestServer, instance: &str, body: &[u8]) -> TestRequest<'a> {
    let request = server.put(&format!("{BASE}/worlds/{WORLD}/bundle/{instance}"));
    request.with_master_key().header(HASH_HEADER, &sha256_hex(body)).bytes("application/zip", body.to_vec())
}

#[tokio::test]
async fn refuses_a_bundle_that_is_not_what_it_should_be() {
    let server = TestServer::with(&[("MCCENTRAL_WORLD_BUNDLE_MAX_MB", "1")]).await;
    create_network(&server).await;
    lease(&server, WORLD, A).expect(200).await;
    let to_a = || server.put(&format!("{BASE}/worlds/{WORLD}/bundle/{A}")).with_master_key();

    upload(&server, B, ZIP).expect_error(409, "lease_not_held").await;
    let wrong_hash = to_a().header(HASH_HEADER, &"f".repeat(64)).bytes("application/zip", ZIP);
    wrong_hash.expect_error(400, "checksum_mismatch").await;
    to_a().bytes("application/zip", ZIP).expect_error(400, "content_sha256_required").await;
    let text = to_a().header(HASH_HEADER, &sha256_hex(ZIP)).bytes("text/plain", ZIP);
    text.expect_error(400, "invalid_content_type").await;
    let too_large = upload(&server, A, &vec![1; 1024 * 1024 + 1]).expect_error(413, "bundle_too_large").await;
    assert_eq!(too_large["details"], json!({ "max_bytes": 1024 * 1024 }));
    let info = server.get(&format!("{BASE}/worlds/{WORLD}/bundle/info")).with_master_key();
    info.expect_error(404, "bundle_not_found").await;
    assert_eq!(server.storage.count(), 0);
    upload(&server, A, &vec![1; 1024 * 1024]).expect(200).await;
}

#[tokio::test]
async fn accepts_a_signed_upload_whose_signature_covers_the_declared_hash() {
    let server = TestServer::with(&[]).await;
    create_network(&server).await;
    lease(&server, WORLD, A).expect(200).await;
    let key = server.issue_central_key("one", &["mcrealm"]).await;
    let bundle = |body: &'static [u8]| {
        let request = server.put(&format!("{BASE}/worlds/{WORLD}/bundle/{A}"));
        request.header(HASH_HEADER, &sha256_hex(body)).bytes("application/zip", body)
    };
    bundle(ZIP).signed_by(&key).expect(200).await;
    let forged = bundle(ZIP).signature(&key);
    bundle(b"PK\x03\x04 something else").header("authorization", &forged).expect(401).await;
}
