//! Tests of `central::mcmultiverse`, and so of what it shares with MCRealm.

use futures_util::future::join_all;
use serde_json::{Value, json};

use crate::support::database::every_database;
use crate::support::server::TestServer;

const BASE: &str = "/api/mcmultiverse";
const ACCOUNT: &str = "/api/mcmultiverse/accounts/player/11111111-2222-3333-4444-555555555555";
const PLAYER: &str = "11111111-2222-3333-4444-555555555555";
const SERVER_A: &str = "aaaaaaaa-0000-0000-0000-000000000001";
const SERVER_B: &str = "bbbbbbbb-0000-0000-0000-000000000002";
const WORLD: &str = "cccccccc-0000-0000-0000-000000000003";
const OTHER_WORLD: &str = "dddddddd-0000-0000-0000-000000000004";
/// How many requests race in a test about a race.
const RACERS: usize = 8;

async fn get(server: &TestServer, path: &str) -> Value {
    server.get(path).with_master_key().expect(200).await
}

async fn put(server: &TestServer, path: &str, body: Value) -> Value {
    server.put(path).with_master_key().json(body).expect(200).await
}

async fn take_session(server: &TestServer, id: &str) -> Value {
    let path = format!("{ACCOUNT}/session");
    server.post(&path).with_master_key().json(json!({ "server_id": id })).expect(200).await
}

fn world_session() -> String {
    format!("{BASE}/accounts/world/{WORLD}/session")
}

/// Gives a server the world, with its chests, when it is free or its lock is 30 seconds old.
async fn take_world(server: &TestServer, id: &str) {
    server.post(&world_session()).with_master_key().json(json!({ "server_id": id })).expect(200).await;
}

/// What a page write of `SERVER_A` sends.
fn page(contents: &str) -> Value {
    json!({ "contents": contents, "session": { "server_id": SERVER_A } })
}

/// The id of racer `n`.
fn id(n: usize) -> String {
    format!("eeeeeeee-0000-0000-0000-{n:012}")
}

#[tokio::test]
async fn refuses_a_request_without_the_server_token() {
    let server = TestServer::with(&[]).await;
    server.get(&format!("{BASE}/worlds")).expect(401).await;
}

every_database! {
    async fn creates_an_account_once_with_one_page_of_each_kind(server: TestServer) {
        let first = server.put(ACCOUNT).with_master_key().expect(201).await;
        let account = json!({
            "account_type": "player",
            "account_uuid": PLAYER,
            "inventory_page_limit": 1,
            "enderchest_page_limit": 1,
            "personal_world_limit": 1,
            "created_at": "2026-01-01T00:00:00.000Z",
            "updated_at": "2026-01-01T00:00:00.000Z",
        });
        assert_eq!(first["account"], account);
        assert_eq!(server.put(ACCOUNT).with_master_key().expect(200).await["account"], account);
        let missing = format!("{BASE}/accounts/player/99999999-2222-3333-4444-555555555555");
        server.get(&missing).with_master_key().expect_error(404, "account_not_found").await;
    }

    async fn raises_page_limits_and_refuses_a_limit_below_one(server: TestServer) {
        let path = format!("{ACCOUNT}/property");
        let limits = |body: Value| server.patch(&path).with_master_key().json(body);
        limits(json!({ "inventory_page_limit": 3 })).expect_error(404, "account_not_found").await;
        server.put(ACCOUNT).with_master_key().expect(201).await;
        let raised = limits(json!({ "inventory_page_limit": 3 })).expect(200).await;
        assert_eq!(raised["account"]["inventory_page_limit"], 3);
        assert_eq!(raised["account"]["enderchest_page_limit"], 1);
        limits(json!({ "enderchest_page_limit": 0 })).expect_error(400, "validation_failed").await;
        limits(json!({})).expect_error(400, "validation_failed").await;
    }

    async fn raises_the_number_of_personal_worlds(server: TestServer) {
        let add = |amount: i64| server.post(&format!("{ACCOUNT}/personal-worlds")).with_master_key().json(json!({ "add": amount }));
        // A reward may come before the player ever joined, and two may come at once.
        assert_eq!(add(2).expect(200).await["account"]["personal_world_limit"], 3);
        tokio::join!(add(1).expect(200), add(1).expect(200));
        assert_eq!(get(&server, ACCOUNT).await["account"]["personal_world_limit"], 5);
        let set = |limit: i64| server.patch(&format!("{ACCOUNT}/property")).with_master_key()
            .json(json!({ "personal_world_limit": limit }));
        assert_eq!(set(0).expect(200).await["account"]["personal_world_limit"], 0);
        assert_eq!(add(1000).expect(200).await["account"]["personal_world_limit"], 1000);
        assert_eq!(add(1).expect(200).await["account"]["personal_world_limit"], 1000);
        set(1001).expect_error(400, "validation_failed").await;
        add(0).expect_error(400, "validation_failed").await;
    }

    async fn remembers_a_void_world(server: TestServer) {
        let path = format!("{BASE}/worlds/{WORLD}");
        let world = put(&server, &path, json!({ "world_name": "sky", "environment": "void" })).await;
        assert_eq!(world["world"]["environment"], "void");
        let wrong = json!({ "world_name": "sky", "environment": "flat" });
        server.put(&path).with_master_key().json(wrong).expect_error(400, "validation_failed").await;
    }

    async fn gives_a_session_to_one_server_at_a_time_until_its_lock_is_stale(server: TestServer) {
        let path = format!("{ACCOUNT}/session");
        let by_b = || server.post(&path).with_master_key().json(json!({ "server_id": SERVER_B, "stale_seconds": 30 }));
        let release = |id: &str| server.delete(&path).with_master_key().json(json!({ "server_id": id })).expect(200);

        take_session(&server, SERVER_A).await;
        take_session(&server, SERVER_A).await;
        let held = by_b().expect_error(409, "session_held").await;
        assert_eq!(held["details"], json!({ "held_by": SERVER_A, "locked_at": "2026-01-01T00:00:00.000Z" }));

        server.clock.set(server.state.now().plus_seconds(31));
        by_b().expect(200).await;
        assert_eq!(release(SERVER_A).await["released"], false);
        assert_eq!(release(SERVER_B).await["released"], true);
    }

    async fn renews_only_the_session_a_server_holds(server: TestServer) {
        let path = format!("{ACCOUNT}/session");
        let renew = |id: &str| {
            let body = json!({ "server_id": id, "stale_seconds": 30, "renew": true });
            server.post(&path).with_master_key().json(body)
        };
        renew(SERVER_A).expect_error(409, "session_lost").await;
        take_session(&server, SERVER_A).await;
        server.clock.set(server.state.now().plus_seconds(31));
        assert_eq!(renew(SERVER_A).expect(200).await["session"]["locked_at"], "2026-01-01T00:00:31.000Z");
        server.clock.set(server.state.now().plus_seconds(31));
        // Stale, but nobody took it, and a renewal of another server does not take it either.
        renew(SERVER_B).expect_error(409, "session_lost").await;
        take_session(&server, SERVER_B).await;
        renew(SERVER_A).expect_error(409, "session_lost").await;
    }

    async fn a_server_that_lost_the_session_overwrites_nothing(server: TestServer) {
        take_session(&server, SERVER_A).await;
        put(&server, &format!("{ACCOUNT}/inventory/1"), page("b2xk")).await;
        // A stalls, B takes over and stores, then A wakes up and stores what it still has.
        server.clock.set(server.state.now().plus_seconds(31));
        take_session(&server, SERVER_B).await;
        let by_b = json!({ "contents": "bmV3", "session": { "server_id": SERVER_B } });
        put(&server, &format!("{ACCOUNT}/inventory/1"), by_b).await;
        let late = json!({
            "inventory": [{ "page_number": 1, "contents": "b2xk" }],
            "equipment": "b2xk",
            "session": { "server_id": SERVER_A, "release": true },
        });
        for (path, body) in [("snapshot", late), ("inventory/1", page("b2xk")), ("equipment", page("b2xk"))] {
            let request = server.put(&format!("{ACCOUNT}/{path}")).with_master_key().json(body);
            request.expect_error(409, "session_lost").await;
        }
        assert_eq!(get(&server, &format!("{ACCOUNT}/inventory/1")).await["page"]["contents"], "bmV3");
        server.get(&format!("{ACCOUNT}/equipment")).with_master_key().expect(404).await;
        let without = server.put(&format!("{ACCOUNT}/inventory/1")).with_master_key().json(json!({ "contents": "eA==" }));
        without.expect_error(400, "validation_failed").await;
    }

    async fn stores_inventory_and_ender_chest_pages_apart(server: TestServer) {
        take_session(&server, SERVER_A).await;
        for (path, contents) in [
            ("inventory/1", "aW52MQ=="),
            ("inventory/2", "aW52Mg=="),
            ("enderchest/1", "ZW5kMQ=="),
            ("inventory/1", "aW52MWI="),
        ] {
            put(&server, &format!("{ACCOUNT}/{path}"), page(contents)).await;
        }
        let at = "2026-01-01T00:00:00.000Z";
        let pages = json!({ "pages": [
            { "page_number": 1, "contents": "aW52MWI=", "updated_at": at },
            { "page_number": 2, "contents": "aW52Mg==", "updated_at": at },
        ] });
        assert_eq!(get(&server, &format!("{ACCOUNT}/inventory")).await, pages);
        let ender = get(&server, &format!("{ACCOUNT}/enderchest/1")).await;
        assert_eq!(ender["page"]["contents"], "ZW5kMQ==");
        let missing = server.get(&format!("{ACCOUNT}/enderchest/2")).with_master_key();
        missing.expect_error(404, "page_not_found").await;
        for (path, contents) in [("inventory/0", "eA=="), ("inventory/1", "")] {
            let refused = server.put(&format!("{ACCOUNT}/{path}")).with_master_key();
            refused.json(page(contents)).expect(400).await;
        }
    }

    async fn saves_a_whole_snapshot_and_releases_the_lock_in_one_request(server: TestServer) {
        take_session(&server, SERVER_A).await;
        let snapshot = json!({
            "inventory": [
                { "page_number": 1, "contents": "cDE=" },
                { "page_number": 2, "contents": "cDI=" },
            ],
            "equipment": "ZXF1aXA=",
            "enderchest": [{ "page_number": 1, "contents": "ZTE=" }],
            "session": { "server_id": SERVER_A, "release": true },
        });
        put(&server, &format!("{ACCOUNT}/snapshot"), snapshot).await;
        let equipment = get(&server, &format!("{ACCOUNT}/equipment")).await;
        assert_eq!(equipment["equipment"]["contents"], "ZXF1aXA=");
        let pages = get(&server, &format!("{ACCOUNT}/inventory")).await;
        assert_eq!(pages["pages"].as_array().unwrap().len(), 2);
        take_session(&server, SERVER_B).await;
    }

    async fn accepts_a_snapshot_larger_than_the_general_body_limit(server: TestServer) {
        take_session(&server, SERVER_A).await;
        let big = "A".repeat(1_500_000);
        let snapshot = json!({
            "inventory": [{ "page_number": 1, "contents": big }],
            "session": { "server_id": SERVER_A },
        });
        put(&server, &format!("{ACCOUNT}/snapshot"), snapshot).await;
        assert_eq!(get(&server, &format!("{ACCOUNT}/inventory/1")).await["page"]["contents"], big);
    }

    async fn registers_worlds_by_unique_name_and_stores_chests_per_position(server: TestServer) {
        let world = put(&server, &format!("{BASE}/worlds/{WORLD}"), json!({ "world_name": "farm" })).await;
        assert_eq!(world["world"]["id"], WORLD);
        assert_eq!(world["world"]["world_name"], "farm");
        assert_eq!(world["world"]["environment"], "normal");
        assert_eq!(world["world"]["account_type"], Value::Null);
        let other = server.put(&format!("{BASE}/worlds/{OTHER_WORLD}")).with_master_key();
        other.json(json!({ "world_name": "farm" })).expect_error(409, "world_name_taken").await;
        assert_eq!(get(&server, &format!("{BASE}/worlds")).await["worlds"].as_array().unwrap().len(), 1);
        assert_eq!(get(&server, &format!("{BASE}/worlds/by-name/farm")).await, world);

        let chest = |x: i64| format!("{BASE}/worlds/{WORLD}/chests/{x}/64/-5");
        take_world(&server, SERVER_A).await;
        put(&server, &chest(10), json!({ "contents": "bGVmdA==", "server_id": SERVER_A })).await;
        put(&server, &chest(11), json!({ "contents": "cmlnaHQ=", "server_id": SERVER_A })).await;
        let delete = || server.delete(&chest(10)).with_master_key().json(json!({ "server_id": SERVER_A })).expect(200);
        assert_eq!(delete().await, json!({ "deleted": true }));
        assert_eq!(delete().await, json!({ "deleted": false }));
        server.get(&chest(10)).with_master_key().expect_error(404, "chest_not_found").await;
        assert_eq!(get(&server, &chest(11)).await["chest"]["contents"], "cmlnaHQ=");

        server.delete(&format!("{BASE}/worlds/{WORLD}")).with_master_key().expect(404).await;
        let closed = server.post(&format!("{BASE}/worlds/{WORLD}/close")).with_master_key().expect(200).await;
        assert_eq!(closed["world"]["status"], "closed");
        assert_eq!(get(&server, &chest(11)).await["chest"]["contents"], "cmlnaHQ=");
    }

    async fn only_the_server_that_holds_a_world_writes_its_chests(server: TestServer) {
        put(&server, &format!("{BASE}/worlds/{WORLD}"), json!({ "world_name": "farm" })).await;
        let chest = format!("{BASE}/worlds/{WORLD}/chests/1/2/3");
        let save = |by: Value, contents: &str| {
            server.put(&chest).with_master_key().json(json!({ "contents": contents, "server_id": by }))
        };
        let delete = |body: Value| server.delete(&chest).with_master_key().json(body);
        for by in [json!(SERVER_A), Value::Null] {
            save(by, "eA==").expect_error(409, "session_lost").await;
        }
        take_world(&server, SERVER_A).await;
        save(json!(SERVER_A), "b2xk").expect(200).await;

        // A lost the database, B takes the world and changes the chest.
        server.clock.set(server.state.now().plus_seconds(31));
        take_world(&server, SERVER_B).await;
        save(json!(SERVER_B), "bmV3").expect(200).await;
        let release = server.delete(&world_session()).with_master_key().json(json!({ "server_id": SERVER_B }));
        release.expect(200).await;

        // A is back. B is gone, and still what A has is old.
        save(json!(SERVER_A), "b2xk").expect_error(409, "session_lost").await;
        delete(json!({ "server_id": SERVER_A })).expect_error(409, "session_lost").await;
        delete(json!({})).expect_error(409, "session_lost").await;
        assert_eq!(get(&server, &chest).await["chest"]["contents"], "bmV3");
    }

    async fn a_world_that_changes_hands_keeps_the_chest_of_its_new_server(server: TestServer) {
        put(&server, &format!("{BASE}/worlds/{WORLD}"), json!({ "world_name": "farm" })).await;
        take_world(&server, SERVER_A).await;
        server.clock.set(server.state.now().plus_seconds(31));
        let chest = format!("{BASE}/worlds/{WORLD}/chests/1/2/3");
        let save = |by: &str, contents: &str| {
            server.put(&chest).with_master_key().json(json!({ "contents": contents, "server_id": by }))
        };
        // A write of the old server that comes first proves that nobody had the world, and refreshes its lock.
        let new_server = async {
            let take = server.post(&world_session()).with_master_key().json(json!({ "server_id": SERVER_B })).send();
            let is_taken = take.await.status == 200;
            if is_taken {
                save(SERVER_B, "bmV3").expect(200).await;
            }
            is_taken
        };
        let old_server = join_all((0..RACERS).map(|_| save(SERVER_A, "b2xk").send()));
        let (is_taken, answers) = tokio::join!(new_server, old_server);
        assert!(answers.iter().all(|answer| [200, 409].contains(&answer.status.as_u16())));
        let expected = if is_taken { "bmV3" } else { "b2xk" };
        assert_eq!(get(&server, &chest).await["chest"]["contents"], expected);
    }

    async fn keeps_whether_a_world_drops_items_on_death(server: TestServer) {
        let path = format!("{BASE}/worlds/{WORLD}");
        let set = |body: Value| server.put(&format!("{path}/drop-on-death")).with_master_key().json(body);
        set(json!({ "drop_on_death": true })).expect_error(404, "world_not_found").await;
        let register = || put(&server, &path, json!({ "world_name": "farm" }));
        assert_eq!(register().await["world"]["drop_on_death"], false);
        assert_eq!(set(json!({ "drop_on_death": true })).expect(200).await["world"]["drop_on_death"], true);
        // Every start of a server registers its worlds again.
        assert_eq!(register().await["world"]["drop_on_death"], true);
        assert_eq!(get(&server, &format!("{BASE}/worlds")).await["worlds"][0]["drop_on_death"], true);
        set(json!({ "drop_on_death": 1 })).expect_error(400, "validation_failed").await;
        assert_eq!(set(json!({ "drop_on_death": false })).expect(200).await["world"]["drop_on_death"], false);
    }

    async fn gives_a_world_an_owner_account(server: TestServer) {
        let path = format!("{BASE}/worlds/{WORLD}");
        let owned = json!({ "world_name": "home", "account_type": "player", "account_uuid": PLAYER });
        let world = put(&server, &path, owned).await;
        assert_eq!(world["world"]["account_type"], "player");
        assert_eq!(world["world"]["account_uuid"], PLAYER);
        let half = json!({ "world_name": "home", "account_type": "player" });
        server.put(&path).with_master_key().json(half).expect_error(400, "validation_failed").await;
    }

    async fn gives_a_free_session_to_one_of_the_servers_that_ask_at_once(server: TestServer) {
        let ask = |n| {
            let request = server.post(&format!("{ACCOUNT}/session")).with_master_key();
            request.json(json!({ "server_id": id(n) })).send()
        };
        let answers = join_all((0..RACERS).map(ask)).await;
        let winners: Vec<_> = answers.iter().filter(|answer| answer.status == 200).collect();
        assert_eq!(winners.len(), 1);
        assert!(answers.iter().all(|answer| answer.status == 200 || answer.status == 409));
    }

    async fn gives_a_stale_session_to_one_of_the_servers_that_ask_at_once(server: TestServer) {
        take_session(&server, SERVER_A).await;
        server.clock.set(server.state.now().plus_seconds(31));
        let ask = |n| {
            let request = server.post(&format!("{ACCOUNT}/session")).with_master_key();
            request.json(json!({ "server_id": id(n), "stale_seconds": 30 })).send()
        };
        let answers = join_all((0..RACERS).map(ask)).await;
        assert_eq!(answers.iter().filter(|answer| answer.status == 200).count(), 1);
        assert_eq!(answers.iter().filter(|answer| answer.status == 409).count(), RACERS - 1);
    }

    async fn starts_the_sessions_of_many_new_accounts_at_once(server: TestServer) {
        let ask = |n| {
            let request = server.post(&format!("{BASE}/accounts/player/{}/session", id(n))).with_master_key();
            request.json(json!({ "server_id": SERVER_A })).expect(200)
        };
        join_all((0..RACERS).map(ask)).await;
    }

    async fn saves_the_pages_of_one_account_at_once(server: TestServer) {
        take_session(&server, SERVER_A).await;
        let save = |n| {
            let request = server.put(&format!("{ACCOUNT}/inventory/{}", n % 4 + 1)).with_master_key();
            request.json(page("eA==")).expect(200)
        };
        join_all((0..RACERS).map(save)).await;
        let pages = get(&server, &format!("{ACCOUNT}/inventory")).await;
        assert_eq!(pages["pages"].as_array().unwrap().len(), 4);
    }

    async fn gives_a_world_name_to_one_of_the_worlds_that_ask_at_once(server: TestServer) {
        let create = |n: usize| {
            let request = server.put(&format!("{BASE}/worlds/{}", id(n))).with_master_key();
            request.json(json!({ "world_name": "spawn" })).send()
        };
        let answers = join_all((0..RACERS).map(create)).await;
        assert_eq!(answers.iter().filter(|answer| answer.status == 200).count(), 1);
        assert_eq!(answers.iter().filter(|answer| answer.status == 409).count(), RACERS - 1);
        assert_eq!(get(&server, &format!("{BASE}/worlds")).await["worlds"].as_array().unwrap().len(), 1);
    }

    async fn registers_many_worlds_at_once(server: TestServer) {
        let create = |n: usize| {
            let request = server.put(&format!("{BASE}/worlds/{}", id(n))).with_master_key();
            request.json(json!({ "world_name": format!("world_{n}") })).expect(200)
        };
        join_all((0..RACERS).map(create)).await;
    }

    async fn finds_an_account_by_its_unique_name(server: TestServer) {
        let party = |n: usize| format!("{BASE}/accounts/party/{}/name", id(n));
        let name = |n: usize, name: &str| server.put(&party(n)).with_master_key().json(json!({ "name": name }));
        name(1, "the-boys").expect(200).await;
        name(1, "the-boys").expect(200).await;
        name(2, "the-boys").expect_error(409, "name_taken").await;
        name(2, "The Boys").expect_error(400, "validation_failed").await;
        name(2, "the-girls").expect(200).await;

        let found = get(&server, &format!("{BASE}/account-names/party/the-boys")).await;
        assert_eq!(found["account"], json!({ "account_type": "party", "account_uuid": id(1), "name": "the-boys" }));
        let missing = format!("{BASE}/account-names/clan/the-boys");
        server.get(&missing).with_master_key().expect_error(404, "name_not_found").await;
        let search = |query: &str| format!("{BASE}/account-names?account_type=party&{query}");
        let names = |found: Value| found["accounts"].as_array().unwrap().iter().map(|a| a["name"].clone()).collect::<Vec<_>>();
        assert_eq!(names(get(&server, &search("name=the-")).await), ["the-boys", "the-girls"]);
        assert_eq!(names(get(&server, &search("name=the-&limit=1")).await), ["the-boys"]);
        assert_eq!(names(get(&server, &search("name=%25")).await), Vec::<Value>::new());

        assert_eq!(server.delete(&party(1)).with_master_key().expect(200).await["cleared"], true);
        name(2, "the-boys").expect(200).await;
        assert_eq!(get(&server, &party(2)).await["account"]["name"], "the-boys");
    }

    async fn a_player_takes_the_name_minecraft_gave_them(server: TestServer) {
        for n in [1, 2] {
            put(&server, &format!("{BASE}/accounts/player/{}/name", id(n)), json!({ "name": "steve_01" })).await;
        }
        let found = get(&server, &format!("{BASE}/account-names/player/steve_01")).await;
        assert_eq!(found["account"]["account_uuid"], id(2));
    }

    async fn deletes_an_account_only_for_the_server_that_holds_it(server: TestServer) {
        put(&server, &format!("{ACCOUNT}/name"), json!({ "name": "steve" })).await;
        take_session(&server, SERVER_A).await;
        for path in ["inventory/1", "enderchest/1", "equipment"] {
            put(&server, &format!("{ACCOUNT}/{path}"), page("aW52")).await;
        }
        let delete = |id: &str| server.delete(ACCOUNT).with_master_key().json(json!({ "server_id": id }));
        delete(SERVER_B).expect_error(409, "session_lost").await;
        assert_eq!(get(&server, &format!("{ACCOUNT}/inventory/1")).await["page"]["contents"], "aW52");

        delete(SERVER_A).expect(200).await;
        for path in ["", "/inventory/1", "/enderchest/1", "/equipment", "/name"] {
            server.get(&format!("{ACCOUNT}{path}")).with_master_key().expect(404).await;
        }
        delete(SERVER_A).expect_error(409, "session_lost").await;
        server.put(ACCOUNT).with_master_key().expect(201).await;
    }
}
