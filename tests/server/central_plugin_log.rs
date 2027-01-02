//! Tests of the log of every plugin under `/api/mclibs/log`.

use serde_json::{Value, json};

use crate::support::database::every_database;
use crate::support::server::TestServer;

/// When every test starts, in milliseconds.
const NOW: i64 = 1_767_225_600_000;
const DAY: i64 = 86_400_000;
const RECORD: &str = "/api/mclibs/log/record";
const STATISTICS: &str = "/api/mclibs/log/statistics";
const SERVER: &str = "aaaaaaaa-0000-0000-0000-000000000001";
const RUN: &str = "cccccccc-0000-0000-0000-000000000003";
const PLAYER: &str = "11111111-2222-3333-4444-555555555555";
const STAFF: &str = "11111111-2222-3333-4444-666666666666";

fn id(n: i64) -> String {
    format!("eeeeeeee-0000-0000-0000-{n:012}")
}

fn entry(n: i64, plugin: &str, category: &str, severity: &str, at: i64) -> Value {
    json!({
        "id": id(n), "plugin": plugin, "plugin_version": "1.0.0", "event_type": "wallet.changed", "category": category,
        "severity": severity, "source": "storage", "occurred_at": at, "player_id": PLAYER, "actor_type": "player",
        "actor_id": STAFF, "actor_name": "Dana", "attributes": { "before": "it's ? \"here\"", "after": "é" },
    })
}

fn batch(entries: Vec<Value>) -> Value {
    json!({ "server_id": SERVER, "instance_id": RUN, "entries": entries })
}

async fn found(server: &TestServer, mut filter: Value) -> Vec<Value> {
    let defaults = json!({ "audit": false, "from": 0, "to": NOW + DAY, "limit": 100 });
    for (name, value) in defaults.as_object().unwrap() {
        if filter.get(name).is_none() {
            filter[name] = value.clone();
        }
    }
    let page = server.post("/api/mclibs/log/entries").with_master_key().json(filter).expect(200).await;
    page["entries"].as_array().unwrap().clone()
}

fn ids(entries: &[Value]) -> Vec<&str> {
    entries.iter().map(|entry| entry["id"].as_str().unwrap()).collect()
}

every_database! {
    async fn keeps_each_entry_once_and_finds_it(server: TestServer) {
        let body = batch(vec![
            entry(1, "MCPass", "operation", "info", NOW - 2),
            entry(2, "MCPass", "operation", "error", NOW - 1),
            entry(3, "MCPass", "audit", "info", NOW),
            entry(4, "MCEconomy", "activity", "debug", NOW),
        ]);
        for _ in 0..2 {
            server.post(RECORD).with_master_key().json(body.clone()).expect(200).await;
        }
        let of_pass = found(&server, json!({ "plugin": "MCPass" })).await;
        assert_eq!(ids(&of_pass), [id(2), id(1)]);
        assert_eq!(of_pass[0], json!({
            "id": id(2), "plugin": "MCPass", "plugin_version": "1.0.0", "event_type": "wallet.changed",
            "category": "operation", "severity": "error", "source": "storage", "occurred_at": NOW - 1, "recorded_at": NOW,
            "server_id": SERVER, "instance_id": RUN, "player_id": PLAYER, "actor_type": "player", "actor_id": STAFF,
            "actor_name": "Dana", "correlation_id": null, "attributes": { "before": "it's ? \"here\"", "after": "é" },
        }));
        assert_eq!(ids(&found(&server, json!({ "audit": true })).await), [id(3)]);
        assert_eq!(ids(&found(&server, json!({ "min_severity": "warning" })).await), [id(2)]);
        assert_eq!(found(&server, json!({ "player_id": STAFF })).await.len(), 3);
        assert_eq!(found(&server, json!({ "player_id": PLAYER, "event_type": "other" })).await.len(), 0);
        assert_eq!(ids(&found(&server, json!({ "to": NOW - 1 })).await), [id(1)]);
    }

    async fn pages_lose_and_repeat_nothing(server: TestServer) {
        let rows = (1..=5).map(|n| entry(n, "MCPass", "audit", "info", NOW - n / 3)).collect();
        server.post(RECORD).with_master_key().json(batch(rows)).expect(200).await;
        let mut all = Vec::new();
        let mut before = Value::Null;
        loop {
            let page = found(&server, json!({ "audit": true, "limit": 2, "before": before })).await;
            let Some(last) = page.last() else { break };
            before = json!({ "at": last["occurred_at"], "id": last["id"] });
            all.extend(page.iter().map(|row| row["id"].as_str().unwrap().to_owned()));
        }
        assert_eq!(all, [id(2), id(1), id(5), id(4), id(3)]);
    }

    async fn deletes_old_entries_of_one_kind(server: TestServer) {
        let rows = vec![
            entry(1, "MCPass", "activity", "info", NOW - 3 * DAY),
            entry(2, "MCPass", "activity", "info", NOW - 2 * DAY),
            entry(3, "MCPass", "activity", "info", NOW),
            entry(4, "MCPass", "audit", "info", NOW - 3 * DAY),
        ];
        server.post(RECORD).with_master_key().json(batch(rows)).expect(200).await;
        for deleted in [1, 1, 0] {
            let body = json!({ "audit": false, "before": NOW - DAY, "limit": 1 });
            let answer = server.post("/api/mclibs/log/prune").with_master_key().json(body).expect(200).await;
            assert_eq!(answer, json!({ "deleted": deleted }));
        }
        assert_eq!(ids(&found(&server, json!({})).await), [id(3)]);
        assert_eq!(ids(&found(&server, json!({ "audit": true })).await), [id(4)]);
    }

    async fn adds_up_each_entry_once_for_every_question(server: TestServer) {
        let row = |n: i64, day: &str, subject: &str, amount: f64| {
            let mut row = entry(n, "MCEconomy", "audit", "info", NOW + n);
            row["day"] = json!(day);
            row["subject"] = json!(subject);
            row["amount"] = json!(amount);
            row
        };
        let mut refused = row(5, "2026-01-02", "coin", 99.0);
        refused["attributes"]["result"] = json!("refused");
        let mut of_staff = row(6, "2026-02-01", "gold", 1.0);
        of_staff["player_id"] = Value::Null;
        let first = vec![row(1, "2026-01-01", "coin", 10.5), row(2, "2026-01-02", "coin", -4.0)];
        let all = vec![
            row(2, "2026-01-02", "coin", -4.0),
            row(3, "2026-01-02", "gold", 7.0),
            entry(4, "MCPass", "audit", "info", NOW),
            refused,
            of_staff,
        ];
        for rows in [first, all] {
            server.post(RECORD).with_master_key().json(batch(rows)).expect(200).await;
        }
        let ask = async |mut body: Value| {
            body["limit"] = json!(10);
            server.post(STATISTICS).with_master_key().json(body).expect(200).await["rows"].clone()
        };
        let sum = |name: &str, times: i64, given: f64, taken: f64, first: i64, last: i64| {
            json!({
                "name": name, "event_type": "wallet.changed", "times": times, "amount_in": given, "amount_out": taken,
                "first_at": NOW + first, "last_at": NOW + last,
            })
        };
        let plugin = "MCEconomy";
        assert_eq!(
            ask(json!({ "plugin": plugin, "buckets": ["2026-01", "2026-02-01"], "group": "type" })).await,
            json!([sum("wallet.changed", 4, 18.5, 4.0, 1, 6)])
        );
        assert_eq!(
            ask(json!({ "plugin": plugin, "buckets": ["2026"], "group": "player", "by_amount": true })).await,
            json!([sum(PLAYER, 3, 17.5, 4.0, 1, 3), sum(STAFF, 1, 1.0, 0.0, 6, 6)])
        );
        assert_eq!(
            ask(json!({ "plugin": plugin, "buckets": ["2026-01"], "group": "subject", "player_id": PLAYER })).await,
            json!([sum("coin", 2, 10.5, 4.0, 1, 2), sum("gold", 1, 7.0, 0.0, 3, 3)])
        );
        let days = json!({ "buckets": ["2026-01-02", "2026-01-01"], "group": "bucket", "subject": "coin" });
        assert_eq!(
            ask(days).await,
            json!([sum("2026-01-01", 1, 10.5, 0.0, 1, 1), sum("2026-01-02", 1, 0.0, 4.0, 2, 2)])
        );
        // An entry without a day counts for its day in UTC, also after the log is deleted.
        let body = json!({ "audit": true, "before": NOW + DAY, "limit": 100 });
        server.post("/api/mclibs/log/prune").with_master_key().json(body).expect(200).await;
        assert_eq!(ask(json!({ "plugin": "MCPass", "buckets": ["2026-01-01"], "group": "type" })).await[0]["times"], 1);
    }

    async fn a_key_writes_only_for_its_own_servers(server: TestServer) {
        let first = server.issue_central_key("first", &["mclibs"]).await;
        let second = server.issue_central_key("second", &["mclibs"]).await;
        let body = batch(vec![entry(1, "MCPass", "audit", "info", NOW)]);
        server.post(RECORD).signed_by(&first).json(body.clone()).expect(200).await;
        server.post(RECORD).signed_by(&second).json(body).expect_error(403, "server_not_yours").await;
    }
}

#[tokio::test]
async fn refuses_what_does_not_fit() {
    let server = TestServer::with(&[]).await;
    let wrong = [
        ("event_type", json!("Wallet Changed")),
        ("category", json!("other")),
        ("severity", json!("loud")),
        ("occurred_at", json!(NOW + DAY)),
        ("player_id", json!("Dana")),
        ("attributes", json!({ "text": "a".repeat(501) })),
        ("day", json!("today")),
    ];
    for (name, value) in wrong {
        let mut row = entry(1, "MCPass", "audit", "info", NOW);
        row[name] = value;
        server.post(RECORD).with_master_key().json(batch(vec![row])).expect_error(400, "validation_failed").await;
    }
    server.post(RECORD).with_master_key().json(batch(Vec::new())).expect_error(400, "validation_failed").await;
    for buckets in [json!([]), json!(["week 1"])] {
        let body = json!({ "buckets": buckets, "group": "type", "limit": 1 });
        server.post(STATISTICS).with_master_key().json(body).expect_error(400, "validation_failed").await;
    }
}
