//! Tests of `central::mcachievement`, as `CentralAchievementStore` of the plugin calls it.

use futures_util::future::join_all;
use serde_json::{Value, json};

use crate::support::database::every_database;
use crate::support::server::TestServer;

const PROGRESS: &str = "/api/mcachievement/accounts/player/11111111-2222-3333-4444-555555555555/progress";
const CLAN: &str = "/api/mcachievement/accounts/clan/11111111-2222-3333-4444-555555555555/progress";

async fn read(server: &TestServer, path: &str) -> Value {
    server.get(path).with_master_key().expect(200).await
}

async fn save(server: &TestServer, path: &str, progress: Value) {
    server.put(path).with_master_key().json(json!({ "progress": progress })).expect(204).await;
}

every_database! {
    async fn a_write_is_merged_and_drops_no_record(server: TestServer) {
        assert_eq!(read(&server, PROGRESS).await, json!({ "progress": [] }));
        let first = json!([
            { "achievementId": "first_steps", "tier": 1, "unlockedAt": 1_735_000_000_123_i64 },
            { "achievementId": "miner", "tier": 0, "unlockedAt": null },
        ]);
        save(&server, PROGRESS, first.clone()).await;
        assert_eq!(read(&server, PROGRESS).await.to_string(), json!({ "progress": first }).to_string());

        let clan = json!([{ "achievementId": "miner", "tier": 3, "unlockedAt": 0 }]);
        save(&server, CLAN, clan.clone()).await;
        // Another server knows an older tier, a later moment, or only its own achievement.
        save(&server, PROGRESS, json!([{ "achievementId": "miner", "tier": 2, "unlockedAt": 456 }])).await;
        save(&server, PROGRESS, json!([
            { "achievementId": "miner", "tier": 1, "unlockedAt": 789 },
            { "achievementId": "first_steps", "tier": 0, "unlockedAt": null },
        ])).await;
        let merged = json!([
            { "achievementId": "first_steps", "tier": 1, "unlockedAt": 1_735_000_000_123_i64 },
            { "achievementId": "miner", "tier": 2, "unlockedAt": 456 },
        ]);
        assert_eq!(read(&server, PROGRESS).await["progress"], merged);
        assert_eq!(read(&server, CLAN).await["progress"], clan);
        save(&server, PROGRESS, json!([])).await;
        assert_eq!(read(&server, PROGRESS).await["progress"], merged);
    }

    async fn writes_at_the_same_time_take_turns(server: TestServer) {
        save(&server, PROGRESS, json!([])).await;
        let version = |tier: i64| {
            json!([
                { "achievementId": "a", "tier": tier, "unlockedAt": null },
                { "achievementId": "b", "tier": tier, "unlockedAt": null },
            ])
        };
        join_all((1..=6).map(|tier| save(&server, PROGRESS, version(tier)))).await;
        assert_eq!(read(&server, PROGRESS).await["progress"], version(6));
    }
}

#[tokio::test]
async fn a_refused_write_changes_nothing() {
    let server = TestServer::with(&[]).await;
    let kept = json!([{ "achievementId": "a", "tier": 1, "unlockedAt": null }]);
    save(&server, PROGRESS, kept.clone()).await;
    let record = |id: &str, tier: i64, at: Value| json!({ "achievementId": id, "tier": tier, "unlockedAt": at });
    for progress in [
        Value::Null,
        json!([record("", 1, Value::Null)]),
        json!([record(&"a".repeat(129), 1, Value::Null)]),
        json!([record("a", -1, Value::Null)]),
        json!([record("a", 1, json!(-1))]),
        json!([record("a", 1, json!(i64::MAX))]),
        json!([record("a", 1, Value::Null), record("a", 2, Value::Null)]),
    ] {
        let request = server.put(PROGRESS).with_master_key().json(json!({ "progress": progress }));
        request.expect_error(400, "validation_failed").await;
    }
    server.put(PROGRESS).with_master_key().json(json!({})).expect_error(400, "validation_failed").await;
    assert_eq!(read(&server, PROGRESS).await["progress"], kept);
}

#[tokio::test]
async fn asks_for_a_key_with_its_scope() {
    let server = TestServer::with(&[]).await;
    server.get(PROGRESS).expect_error(401, "invalid_server_token").await;
    let other = server.issue_central_key("other", &["mcstory"]).await;
    server.get(PROGRESS).signed_by(&other).expect_error(403, "scope_denied").await;
    let own = server.issue_central_key("own", &["mcachievement"]).await;
    server.get(PROGRESS).signed_by(&own).expect(200).await;
}
