//! Tests of items on their way: `central::universe::parcels`.

use futures_util::future::join_all;
use serde_json::{Value, json};

use crate::support::database::every_database;
use crate::support::server::{TestRequest, TestServer};

const MULTIVERSE: &str = "/api/mcmultiverse";
const REALMS: &str = "/api/mcrealm";
const PLAYER: &str = "11111111-2222-3333-4444-555555555555";
const HEIR: &str = "11111111-2222-3333-4444-666666666666";
const SERVER_A: &str = "aaaaaaaa-0000-0000-0000-000000000001";
const SERVER_B: &str = "bbbbbbbb-0000-0000-0000-000000000002";
const WORLD: &str = "cccccccc-0000-0000-0000-000000000003";
const OTHER_WORLD: &str = "cccccccc-0000-0000-0000-000000000004";
const REALM: &str = "dddddddd-0000-0000-0000-000000000005";
const OTHER_REALM: &str = "dddddddd-0000-0000-0000-000000000006";
/// How many requests race in a test about a race.
const RACERS: usize = 8;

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

fn account(base: &str, uuid: &str) -> String {
    format!("{base}/accounts/player/{uuid}")
}

async fn take(server: &TestServer, base: &str, account_type: &str, uuid: &str, by: &str) {
    let session = format!("{base}/accounts/{account_type}/{uuid}/session");
    post(server, &session, json!({ "server_id": by })).expect(200).await;
}

async fn multiverse_world(server: &TestServer, world: &str, by: &str) {
    put(server, &format!("{MULTIVERSE}/worlds/{world}"), json!({ "world_name": world })).expect(200).await;
    take(server, MULTIVERSE, "world", world, by).await;
}

fn falling(n: usize, world: &str) -> Value {
    json!({ "id": id(n), "contents": "aXRlbXM=", "world_id": world, "x": 1, "y": -64, "z": -3 })
}

/// A death: the page is emptied and its items are on their way.
fn death(parcels: &[Value]) -> Value {
    json!({
        "inventory": [{ "page_number": 1, "contents": "ZW1wdHk=" }],
        "sent": parcels,
        "session": { "server_id": SERVER_A },
    })
}

fn claim<'a>(server: &'a TestServer, by: &str, known: &[String]) -> TestRequest<'a> {
    let body = json!({ "server_id": by, "claimed_by": by, "world_ids": [WORLD, OTHER_WORLD], "known": known });
    post(server, &format!("{MULTIVERSE}/item-parcels/claim"), body)
}

/// The numbers of the parcels in an answer.
fn ids(answer: &Value) -> Vec<String> {
    let parcels = answer["item_parcels"].as_array().expect("a list");
    parcels.iter().map(|parcel| parcel["id"].as_str().unwrap().to_owned()).collect()
}

every_database! {
    async fn a_death_empties_the_page_and_sends_its_items_in_one_step(server: TestServer) {
        let (player, snapshot) = (account(MULTIVERSE, PLAYER), format!("{}/snapshot", account(MULTIVERSE, PLAYER)));
        multiverse_world(&server, WORLD, SERVER_A).await;
        let lost = put(&server, &snapshot, death(&[falling(1, WORLD)]));
        lost.expect_error(409, "session_lost").await;
        assert_eq!(ids(&claim(&server, SERVER_A, &[]).expect(200).await), Vec::<String>::new());

        take(&server, MULTIVERSE, "player", PLAYER, SERVER_A).await;
        put(&server, &snapshot, death(&[falling(1, WORLD)])).expect(200).await;
        assert_eq!(get(&server, &format!("{player}/inventory/1")).await["page"]["contents"], "ZW1wdHk=");
        let expected = json!({ "item_parcels": [falling(1, WORLD)] });
        assert_eq!(claim(&server, SERVER_A, &[]).expect(200).await, expected);
        for wrong in [json!({ "id": id(2), "contents": "eA==" }), json!({ "id": "x", "contents": "eA==", "world_id": WORLD, "x": 1, "y": 1, "z": 1 })] {
            put(&server, &snapshot, death(&[wrong])).expect_error(400, "validation_failed").await;
        }
    }

    async fn a_request_that_is_sent_again_brings_no_items_back(server: TestServer) {
        let snapshot = format!("{}/snapshot", account(MULTIVERSE, PLAYER));
        multiverse_world(&server, WORLD, SERVER_A).await;
        take(&server, MULTIVERSE, "player", PLAYER, SERVER_A).await;
        put(&server, &snapshot, death(&[falling(1, WORLD)])).expect(200).await;
        // The answer to a claim got lost, so the server that asks again gets the parcel again.
        for _ in 0..2 {
            assert_eq!(ids(&claim(&server, SERVER_A, &[]).expect(200).await), [id(1)]);
        }
        assert_eq!(ids(&claim(&server, SERVER_A, &[id(1)]).expect(200).await), Vec::<String>::new());

        let finish = |by: &str| {
            let body = json!({ "claimed_by": by, "ids": [id(1)] });
            post(&server, &format!("{MULTIVERSE}/item-parcels/finish"), body)
        };
        finish(SERVER_B).expect(200).await;
        let open = get(&server, &format!("{MULTIVERSE}/item-parcels/claimed")).await;
        assert_eq!(ids(&open), [id(1)]);
        assert_eq!(open["item_parcels"][0]["claimed_by"], SERVER_A);
        for _ in 0..2 {
            finish(SERVER_A).expect(200).await;
        }
        put(&server, &snapshot, death(&[falling(1, WORLD)])).expect(200).await;
        assert_eq!(ids(&claim(&server, SERVER_A, &[]).expect(200).await), Vec::<String>::new());
        assert_eq!(ids(&get(&server, &format!("{MULTIVERSE}/item-parcels/claimed")).await), Vec::<String>::new());
    }

    async fn only_the_server_that_has_the_world_drops_its_parcels(server: TestServer) {
        multiverse_world(&server, WORLD, SERVER_A).await;
        multiverse_world(&server, OTHER_WORLD, SERVER_B).await;
        take(&server, MULTIVERSE, "player", PLAYER, SERVER_A).await;
        let mut dropped = falling(3, WORLD);
        dropped["is_dropped"] = json!(true);
        let parcels = [falling(1, WORLD), falling(2, OTHER_WORLD), dropped];
        put(&server, &format!("{}/snapshot", account(MULTIVERSE, PLAYER)), death(&parcels)).expect(200).await;
        assert_eq!(ids(&claim(&server, SERVER_B, &[]).expect(200).await), [id(2)]);
        // What the server dropped itself is taken from the start.
        assert_eq!(ids(&claim(&server, SERVER_A, &[id(3)]).expect(200).await), [id(1)]);
        let open = get(&server, &format!("{MULTIVERSE}/item-parcels/claimed")).await;
        assert_eq!(open["item_parcels"].as_array().unwrap().len(), 3);
    }

    async fn one_of_the_claims_that_race_gets_a_parcel(server: TestServer) {
        put(&server, &format!("{REALMS}/worlds/{WORLD}"), json!({ "world_name": "farm" })).expect(200).await;
        create_realm(&server, REALM, "a").await;
        take(&server, REALMS, "player", PLAYER, SERVER_A).await;
        let snapshot = format!("{REALMS}/realms/{REALM}/accounts/player/{PLAYER}/snapshot");
        put(&server, &snapshot, death(&[falling(1, WORLD), falling(2, WORLD)])).expect(200).await;
        // Without instances every server may claim, so only the row decides.
        let claims = (0..RACERS).map(|n| {
            let body = json!({ "claimed_by": id(n), "world_ids": [WORLD] });
            post(&server, &format!("{REALMS}/item-parcels/claim"), body).send()
        });
        let answers = join_all(claims).await;
        assert!(answers.iter().all(|answer| answer.status == 200));
        let mut taken: Vec<String> = answers.iter().flat_map(|answer| ids(&answer.json())).collect();
        taken.sort();
        assert_eq!(taken, [id(1), id(2)]);
    }

    async fn an_heir_gets_the_items_of_a_deleted_account(server: TestServer) {
        let (gone, heir) = (account(MULTIVERSE, PLAYER), account(MULTIVERSE, HEIR));
        let to = |uuid: &str| json!({ "account_type": "player", "account_uuid": uuid });
        take(&server, MULTIVERSE, "player", PLAYER, SERVER_A).await;
        put(&server, &format!("{gone}/snapshot"), death(&[])).expect(200).await;
        // Items that were still on their way to the deleted account go to the heir too.
        let earlier = json!({ "id": id(1), "contents": "b25l", "account": to(PLAYER) });
        let body = json!({ "sent": [earlier], "session": { "server_id": SERVER_A } });
        put(&server, &format!("{gone}/snapshot"), body).expect(200).await;

        let sent = json!({ "id": id(2), "contents": "dHdv", "account": to(HEIR) });
        let delete = |by: &str| {
            let body = json!({ "server_id": by, "heir": to(HEIR), "sent": [sent] });
            server.delete(&gone).with_master_key().json(body)
        };
        delete(SERVER_B).expect_error(409, "session_lost").await;
        assert_eq!(ids(&get(&server, &format!("{heir}/item-parcels")).await), Vec::<String>::new());
        assert_eq!(get(&server, &format!("{gone}/inventory/1")).await["page"]["contents"], "ZW1wdHk=");
        delete(SERVER_A).expect(200).await;
        server.get(&format!("{gone}/inventory/1")).with_master_key().expect(404).await;
        let expected = json!({ "item_parcels": [{ "id": id(1), "contents": "b25l" }, { "id": id(2), "contents": "dHdv" }] });
        assert_eq!(get(&server, &format!("{heir}/item-parcels")).await, expected);

        let received = |by: &str| {
            let body = json!({
                "inventory": [{ "page_number": 1, "contents": "Ym90aA==" }],
                "received": [id(1), id(2)],
                "session": { "server_id": by },
            });
            put(&server, &format!("{heir}/snapshot"), body)
        };
        received(SERVER_A).expect_error(409, "session_lost").await;
        assert_eq!(get(&server, &format!("{heir}/item-parcels")).await, expected);
        take(&server, MULTIVERSE, "player", HEIR, SERVER_A).await;
        for _ in 0..2 {
            received(SERVER_A).expect(200).await;
        }
        assert_eq!(ids(&get(&server, &format!("{heir}/item-parcels")).await), Vec::<String>::new());
    }

    async fn an_account_without_an_heir_leaves_nothing_behind(server: TestServer) {
        let gone = account(MULTIVERSE, PLAYER);
        take(&server, MULTIVERSE, "player", PLAYER, SERVER_A).await;
        let to = json!({ "account_type": "player", "account_uuid": PLAYER });
        let body = json!({
            "sent": [{ "id": id(1), "contents": "b25l", "account": to }],
            "session": { "server_id": SERVER_A },
        });
        put(&server, &format!("{gone}/snapshot"), body).expect(200).await;
        server.delete(&gone).with_master_key().json(json!({ "server_id": SERVER_A })).expect(200).await;
        assert_eq!(ids(&get(&server, &format!("{gone}/item-parcels")).await), Vec::<String>::new());
    }

    async fn items_for_an_heir_stay_in_their_realm(server: TestServer) {
        create_realm(&server, REALM, "a").await;
        create_realm(&server, OTHER_REALM, "b").await;
        let of = |realm: &str, uuid: &str| format!("{REALMS}/realms/{realm}/accounts/player/{uuid}");
        take(&server, REALMS, "player", PLAYER, SERVER_A).await;
        let to = json!({ "account_type": "player", "account_uuid": HEIR });
        let parcel = |realm: Value| json!({ "id": id(1), "contents": "b25l", "account": to, "realm_id": realm });
        let body = |realm: Value| json!({ "sent": [parcel(realm)], "session": { "server_id": SERVER_A } });
        let snapshot = format!("{}/snapshot", of(REALM, PLAYER));
        put(&server, &snapshot, body(Value::Null)).expect_error(400, "validation_failed").await;
        put(&server, &snapshot, body(json!(REALM))).expect(200).await;
        assert_eq!(ids(&get(&server, &format!("{}/item-parcels", of(REALM, HEIR))).await), [id(1)]);
        assert_eq!(ids(&get(&server, &format!("{}/item-parcels", of(OTHER_REALM, HEIR))).await), Vec::<String>::new());
    }
}

async fn create_realm(server: &TestServer, id: &str, name: &str) {
    put(server, &format!("{REALMS}/realm-types/global"), json!({ "display_name": "Global" })).expect(200).await;
    let realm = json!({ "id": id, "realm_type": "global", "realm_name": name, "display_name": name });
    post(server, &format!("{REALMS}/realms"), realm).expect(201).await;
}
