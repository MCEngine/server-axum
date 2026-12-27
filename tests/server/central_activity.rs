//! Tests of the event log, the stays and the metrics: `central::activity`.

use serde_json::{Value, json};
use server_axum::util::clock::Timestamp;

use crate::support::database::every_database;
use crate::support::server::TestServer;

/// When every test starts, in milliseconds.
const NOW: i64 = 1_767_225_600_000;
const MINUTE: i64 = 60_000;
const DAY: i64 = 86_400_000;
const REALMS: &str = "/api/mcrealm/activity";
const WORLDS: &str = "/api/mcmultiverse/activity";
const SERVER_A: &str = "aaaaaaaa-0000-0000-0000-000000000001";
const SERVER_B: &str = "bbbbbbbb-0000-0000-0000-000000000002";
const RUN: &str = "cccccccc-0000-0000-0000-000000000003";
const NEXT_RUN: &str = "cccccccc-0000-0000-0000-000000000004";
const PLAYER: &str = "11111111-2222-3333-4444-555555555555";
const REALM: &str = "dddddddd-0000-0000-0000-000000000005";
const UNIVERSE: &str = "dddddddd-0000-0000-0000-000000000006";
const WORLD: &str = "dddddddd-0000-0000-0000-000000000007";

fn id(n: i64) -> String {
    format!("eeeeeeee-0000-0000-0000-{n:012}")
}

async fn post(server: &TestServer, path: String, body: Value) -> Value {
    server.post(&path).with_master_key().json(body).expect(200).await
}

fn event(n: i64, at: i64, category: &str) -> Value {
    json!({
        "id": id(n), "event_type": "player.joined", "event_version": 1, "category": category, "severity": "info",
        "source": "listener", "occurred_at": at, "network_id": "main", "plugin_version": "1.0.0", "instance_id": RUN,
        "world_id": WORLD, "player_id": PLAYER, "attributes": { "reason": "it's ? \"here\"" }, "schema_version": 1,
    })
}

fn stay(n: i64, from: i64, seen: i64, is_open: bool) -> Value {
    json!({
        "id": id(n), "session_id": id(900), "player_id": PLAYER, "instance_id": RUN, "world_id": WORLD,
        "entered_at": from, "seen_at": seen, "is_open": is_open, "is_estimated": false,
        "end_reason": if is_open { Value::Null } else { json!("quit") },
    })
}

fn in_realm(mut row: Value) -> Value {
    row["realm_id"] = json!(REALM);
    row["universe_id"] = json!(UNIVERSE);
    row
}

async fn record(server: &TestServer, base: &str, what: &str, rows: Vec<Value>) {
    post(server, format!("{base}/record"), json!({ "server_id": SERVER_A, what: rows })).await;
}

async fn stays(server: &TestServer, base: &str, from: i64, to: i64) -> Vec<Value> {
    let page = post(server, format!("{base}/stays"), json!({ "from": from, "to": to, "limit": 100 })).await;
    page["stays"].as_array().unwrap().clone()
}

every_database! {
    async fn an_event_is_stored_once_and_read_in_pages(server: TestServer) {
        let rows: Vec<Value> = (1..=5).map(|n| in_realm(event(n, NOW - n / 2, "activity"))).collect();
        record(&server, REALMS, "events", rows.clone()).await;
        record(&server, REALMS, "events", rows).await;
        record(&server, REALMS, "events", vec![event(6, NOW, "audit")]).await;

        let mut found = Vec::new();
        let mut before = Value::Null;
        loop {
            let query = json!({ "audit": false, "from": 0, "to": NOW + 1, "realm_id": REALM, "limit": 2, "before": before });
            let page = post(&server, format!("{REALMS}/events"), query).await;
            let Some(last) = page["events"].as_array().unwrap().last().cloned() else { break };
            found.extend(page["events"].as_array().unwrap().iter().map(|event| event["id"].as_str().unwrap().to_owned()));
            before = json!({ "at": last["occurred_at"], "id": last["id"] });
            assert_eq!(last["attributes"]["reason"], "it's ? \"here\"");
            assert_eq!((last["server_id"].as_str(), last["recorded_at"].as_i64()), (Some(SERVER_A), Some(NOW)));
        }
        assert_eq!(found, [id(1), id(3), id(2), id(5), id(4)]);

        let audit = json!({ "audit": true, "from": 0, "to": NOW + 1, "event_type": "player.joined", "limit": 10 });
        let audit = post(&server, format!("{REALMS}/events"), audit).await;
        assert_eq!(audit["events"].as_array().unwrap().len(), 1);
    }

    async fn a_stay_never_goes_back(server: TestServer) {
        record(&server, WORLDS, "stays", vec![stay(1, NOW, NOW + MINUTE, true)]).await;
        record(&server, WORLDS, "stays", vec![stay(1, NOW, NOW + 3 * MINUTE, false)]).await;
        // Both arrive late, from a batch that waited.
        record(&server, WORLDS, "stays", vec![stay(1, NOW, NOW + 2 * MINUTE, true)]).await;
        record(&server, WORLDS, "stays", vec![stay(1, NOW, NOW + 3 * MINUTE, true)]).await;
        let rows = stays(&server, WORLDS, NOW, NOW + DAY).await;
        assert_eq!(rows.len(), 1);
        assert_eq!((rows[0]["seen_at"].as_i64(), rows[0]["is_open"].as_bool()), (Some(NOW + 3 * MINUTE), Some(false)));
        assert!(rows[0].get("realm_id").is_none());
    }

    async fn a_range_finds_what_overlaps_it(server: TestServer) {
        record(&server, WORLDS, "stays", vec![
            stay(1, NOW - 10 * MINUTE, NOW - MINUTE, false),
            stay(2, NOW - 10 * MINUTE, NOW + MINUTE, false),
            stay(3, NOW, NOW + MINUTE, false),
            stay(4, NOW + 2 * MINUTE, NOW + 3 * MINUTE, false),
        ]).await;
        let found: Vec<Value> = stays(&server, WORLDS, NOW, NOW + 2 * MINUTE).await.iter().map(|row| row["id"].clone()).collect();
        assert_eq!(found, [id(2), id(3)]);

        let page = |after: Value, scope: Value| json!({ "from": NOW, "to": NOW + DAY, "limit": 1, "after": after, "scope": scope });
        let world = json!({ "kind": "world", "id": WORLD });
        let next = page(json!({ "at": NOW, "id": id(3) }), world);
        assert_eq!(post(&server, format!("{WORLDS}/stays"), next).await["stays"][0]["id"], id(4));
        let elsewhere = page(Value::Null, json!({ "kind": "world", "id": REALM }));
        assert_eq!(post(&server, format!("{WORLDS}/stays"), elsewhere).await["stays"], json!([]));
    }

    async fn the_first_visit_counts_in_every_scope(server: TestServer) {
        record(&server, REALMS, "stays", vec![in_realm(stay(1, NOW, NOW + MINUTE, false))]).await;
        // It came late and is earlier.
        record(&server, REALMS, "stays", vec![in_realm(stay(2, NOW - DAY, NOW - DAY + MINUTE, false))]).await;
        let counted = |from: i64, to: i64| post(&server, format!("{REALMS}/new-players"), json!({ "from": from, "to": to }));
        assert_eq!(counted(NOW, NOW + DAY).await["scopes"], json!([]));
        let scopes = counted(NOW - DAY, NOW).await["scopes"].as_array().unwrap().clone();
        assert_eq!(scopes.len(), 5);
        assert!(scopes.iter().all(|scope| scope["players"] == 1));
        let cohort = json!({ "from": NOW - DAY, "to": NOW, "limit": 10 });
        assert_eq!(post(&server, format!("{REALMS}/cohort"), cohort).await["players"], json!([PLAYER]));
        let first = post(&server, format!("{REALMS}/first-seen"), json!({ "player_id": PLAYER })).await;
        assert_eq!(first["first_seen"], NOW - DAY);
    }

    async fn a_session_goes_on_after_a_transfer_or_a_crash(server: TestServer) {
        let session = |on: &'static str| post(&server, format!("{WORLDS}/session"),
            json!({ "player_id": PLAYER, "server_id": on, "gap_millis": 2 * MINUTE }));
        assert_eq!(session(SERVER_A).await["session_id"], Value::Null);
        record(&server, WORLDS, "stays", vec![stay(1, NOW, NOW + 1, false)]).await;
        assert_eq!(session(SERVER_B).await["session_id"], id(900));
        // Leaving and coming back to the same server is a new session.
        assert_eq!(session(SERVER_A).await["session_id"], Value::Null);
        server.clock.set(Timestamp::from_millis(NOW + 3 * MINUTE).unwrap());
        assert_eq!(session(SERVER_B).await["session_id"], Value::Null);

        record(&server, WORLDS, "stays", vec![stay(2, NOW + 2 * MINUTE, NOW + 3 * MINUTE, true)]).await;
        let recover = |run: &'static str| post(&server, format!("{WORLDS}/recover"),
            json!({ "server_id": SERVER_A, "instance_id": run, "stale_millis": 10 * MINUTE }));
        assert_eq!(recover(RUN).await["closed"], 0);
        assert_eq!(recover(NEXT_RUN).await["closed"], 1);
        let rows = stays(&server, WORLDS, NOW + 2 * MINUTE, NOW + DAY).await;
        assert_eq!((&rows[0]["is_open"], &rows[0]["is_estimated"], &rows[0]["end_reason"], &rows[0]["seen_at"]),
            (&json!(false), &json!(true), &json!("interrupted"), &json!(NOW + 3 * MINUTE)));
        assert_eq!(session(SERVER_A).await["session_id"], id(900));
        // The server was alive after all.
        record(&server, WORLDS, "stays", vec![stay(2, NOW + 2 * MINUTE, NOW + 4 * MINUTE, true)]).await;
        assert_eq!(stays(&server, WORLDS, NOW + 2 * MINUTE, NOW + DAY).await[0]["is_open"], true);
    }

    async fn one_server_at_a_time_calculates(server: TestServer) {
        record(&server, WORLDS, "stays", vec![stay(1, NOW - 9 * DAY, NOW - 9 * DAY + 1, false)]).await;
        // Long after the visit was stored, so the second calculation has nothing to do.
        server.clock.set(Timestamp::from_millis(NOW + 5 * MINUTE).unwrap());
        let claim = |holder: &'static str| post(&server, format!("{WORLDS}/work/claim"),
            json!({ "holder": holder, "lease_millis": MINUTE }));
        let work = claim(RUN).await;
        assert_eq!(work["work"], json!({ "now": NOW + 5 * MINUTE, "done_at": 0, "earliest_changed": NOW - 9 * DAY }));
        assert_eq!(claim(NEXT_RUN).await["work"], Value::Null);
        let finish = |holder: &'static str| post(&server, format!("{WORLDS}/work/finish"), json!({ "holder": holder, "done_at": NOW + 5 * MINUTE }));
        assert_eq!(finish(NEXT_RUN).await["finished"], false);
        assert_eq!(finish(RUN).await["finished"], true);
        server.clock.set(Timestamp::from_millis(NOW + 10 * MINUTE).unwrap());
        assert_eq!(claim(NEXT_RUN).await["work"], json!({ "now": NOW + 10 * MINUTE, "done_at": NOW + 5 * MINUTE, "earliest_changed": null }));

        let period = |players: i64| json!({ "periods": [{ "kind": "day", "zone": "Asia/Bangkok", "scope_kind": "network",
            "from": NOW, "to": NOW + DAY, "calculated_at": NOW, "report": { "unique_players": players } }] });
        for players in [1, 2] {
            server.put(&format!("{WORLDS}/periods")).with_master_key().json(period(players)).expect(200).await;
        }
        let query = json!({ "kind": "day", "zone": "Asia/Bangkok", "from": NOW, "to": NOW + 1, "limit": 10,
            "scope": { "kind": "network" } });
        assert_eq!(post(&server, format!("{WORLDS}/periods"), query).await["reports"], json!([{ "unique_players": 2 }]));
    }

    async fn old_rows_go_in_small_steps(server: TestServer) {
        let rows = (1..=3).map(|n| stay(n, NOW - n * DAY, NOW - n * DAY + 1, false)).collect();
        record(&server, WORLDS, "stays", rows).await;
        let sample = json!({ "id": id(9), "instance_id": RUN, "taken_at": NOW, "metrics": { "tps": 19.5, "players": 3 } });
        record(&server, WORLDS, "samples", vec![sample]).await;
        let prune = |data: &'static str, before: i64| post(&server, format!("{WORLDS}/prune"),
            json!({ "data": data, "before": before, "limit": 1 }));
        assert_eq!(prune("stays", NOW - DAY).await["deleted"], 1);
        assert_eq!(prune("stays", NOW - DAY).await["deleted"], 1);
        assert_eq!(prune("stays", NOW - DAY).await["deleted"], 0);
        assert_eq!(stays(&server, WORLDS, 0, NOW).await.len(), 1);
        for data in ["events", "audit", "periods"] {
            assert_eq!(prune(data, NOW).await["deleted"], 0);
        }
        let samples = post(&server, format!("{WORLDS}/samples"), json!({ "from": NOW, "to": NOW + 1, "limit": 5 })).await;
        assert_eq!(samples["samples"][0]["metrics"], json!({ "tps": 19.5, "players": 3.0 }));
        let health = server.get(&format!("{WORLDS}/health")).with_master_key().expect(200).await;
        assert_eq!(health, json!({ "parcels": 0, "oldest_parcel_millis": null, "stays_since": NOW - DAY }));
    }

    async fn a_key_writes_only_for_its_own_servers(server: TestServer) {
        let first = server.issue_central_key("first", &["mcmultiverse"]).await;
        let second = server.issue_central_key("second", &["mcmultiverse"]).await;
        let path = format!("{WORLDS}/record");
        let body = || json!({ "server_id": SERVER_A, "events": [event(1, NOW, "activity")] });
        server.post(&path).signed_by(&first).json(body()).expect(200).await;
        server.post(&path).signed_by(&second).json(body()).expect_error(403, "server_not_yours").await;
        server.service::<server_axum::modules::central::keys::ApiKeyService>().revoke("first").await.unwrap();
        server.post(&path).signed_by(&second).json(body()).expect(200).await;
    }

    async fn a_server_type_is_stored_when_it_changes(server: TestServer) {
        let save = |id: &'static str, kind: &'static str, at: i64| server.put(&format!("{WORLDS}/server-types"))
            .with_master_key().json(json!({ "server_id": id, "server_type": kind, "since_at": at }));
        save(SERVER_A, "Spigot", NOW - 3 * DAY).expect(200).await;
        save(SERVER_A, "Spigot", NOW - 2 * DAY).expect(200).await;
        save(SERVER_B, "Some New Server", NOW - DAY).expect(200).await;
        save(SERVER_A, "Folia", NOW).expect(200).await;
        let types = |base: &'static str| post(&server, format!("{base}/server-types"), json!({ "limit": 10 }));
        assert_eq!(types(WORLDS).await["servers"], json!([
            { "server_id": SERVER_A, "since_at": NOW, "server_type": "Folia" },
            { "server_id": SERVER_B, "since_at": NOW - DAY, "server_type": "Some New Server" },
            { "server_id": SERVER_A, "since_at": NOW - 3 * DAY, "server_type": "Spigot" },
        ]));
        assert_eq!(types(REALMS).await["servers"], json!([]));
        save(SERVER_A, "", NOW).expect(400).await;
        save(SERVER_A, "Paper", NOW + DAY).expect(400).await;

        let path = format!("{WORLDS}/server-types");
        let body = json!({ "server_id": SERVER_B, "server_type": "Paper", "since_at": NOW });
        let first = server.issue_central_key("first", &["mcmultiverse"]).await;
        let second = server.issue_central_key("second", &["mcmultiverse"]).await;
        server.put(&path).signed_by(&first).json(body.clone()).expect(200).await;
        server.put(&path).signed_by(&second).json(body).expect_error(403, "server_not_yours").await;
    }

    async fn refuses_what_does_not_fit(server: TestServer) {
        let send = |rows: Value| {
            let body = json!({ "server_id": SERVER_A, "events": rows });
            server.post(&format!("{WORLDS}/record")).with_master_key().json(body)
        };
        for (field, wrong) in [
            ("id", json!("x")),
            ("occurred_at", json!(NOW + DAY)),
            ("event_type", json!("Player Joined")),
            ("category", json!("secret")),
            ("realm_id", json!(REALM)),
            ("attributes", json!({ "text": "a".repeat(501) })),
            ("attributes", json!({ "nested": {} })),
        ] {
            let mut row = event(1, NOW, "activity");
            row[field] = wrong;
            send(json!([row])).expect(400).await;
        }
        send(json!(vec![event(1, NOW, "activity"); 1001])).expect(400).await;
        // A newer plugin may send more than this server knows.
        let mut newer = event(1, NOW, "activity");
        newer["trace_id"] = json!("abc");
        send(json!([newer])).expect(200).await;
    }
}
