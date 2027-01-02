//! Tests of the MCStory routes under `/api/mcstory`.

use futures_util::future::join_all;
use serde_json::{Value, json};
use server_axum::util::clock::Timestamp;

use crate::support::database::every_database;
use crate::support::server::{START, TestRequest, TestServer};

const PLAYER: &str = "11111111-2222-3333-4444-555555555555";
const OTHER: &str = "66666666-7777-8888-9999-aaaaaaaaaaaa";
const STORIES: &str = "/api/mcstory/stories";

fn id(n: u32) -> String {
    format!("aaaaaaaa-0000-0000-0000-{n:012}")
}

/// A story of the player, with some fields replaced.
fn story(id: &str, other: Value) -> Value {
    let mut story = json!({
        "id": id,
        "title": "The Fall of the Nether Gate",
        "content": "Steve walked through fire and came back with a legend.",
        "account_type": "player",
        "account_uuid": PLAYER,
        "source": "minecraft",
    });
    story.as_object_mut().unwrap().extend(other.as_object().unwrap().clone());
    story
}

fn add(server: &TestServer, story: Value) -> TestRequest<'_> {
    server.post(STORIES).with_master_key().json(story)
}

/// The last digit of the id of every story.
async fn listed(server: &TestServer, path: &str) -> Vec<u32> {
    let answer = server.get(path).with_master_key().expect(200).await;
    let digit = |story: &Value| story["id"].as_str().unwrap()[35..].parse().unwrap();
    answer["stories"].as_array().unwrap().iter().map(digit).collect()
}

fn award<'a>(server: &'a TestServer, account: &str, key: &str, title: &str) -> TestRequest<'a> {
    let body = json!({ "title": title, "description": "Returned from the Nether alive.", "source": "minecraft" });
    let path = format!("/api/mcstory/accounts/{account}/achievements/{key}");
    server.put(&path).with_master_key().json(body)
}

#[tokio::test]
async fn is_behind_the_shared_secret() {
    TestServer::with(&[]).await.get(STORIES).expect_error(401, "invalid_server_token").await;
}

#[tokio::test]
async fn takes_the_account_type_and_uuid_together_or_not_at_all() {
    let server = TestServer::with(&[]).await;
    let half = add(&server, story(&id(8), json!({ "account_type": null })));
    let error = half.expect_error(400, "validation_failed").await;
    let message = "account_type and account_uuid are given together or not at all.";
    assert_eq!(error["details"]["issues"], json!([{ "path": "account_uuid", "message": message }]));
    for wrong in [
        story(&id(7), json!({ "account_type": "Clan" })),
        story("not-a-uuid", json!({})),
        story(&id(9), json!({ "content": " " })),
    ] {
        add(&server, wrong).expect_error(400, "validation_failed").await;
    }
}

#[tokio::test]
async fn refuses_a_malformed_achievement_key_account_type_or_uuid() {
    let server = TestServer::with(&[]).await;
    let player = format!("player/{PLAYER}");
    award(&server, &player, "Bad-Key", "X").expect_error(400, "invalid_achievement_key").await;
    award(&server, "player/steve", "ok", "X").expect_error(400, "invalid_uuid").await;
    award(&server, &format!("Player/{PLAYER}"), "ok", "X").expect_error(400, "invalid_account_type").await;
}

every_database! {
    async fn archives_a_story_once(server: TestServer) {
        let upper = id(1).to_uppercase();
        let sent = join_all((0..3).map(|_| add(&server, story(&upper, json!({}))).send())).await;
        let mut statuses: Vec<_> = sent.iter().map(|answer| answer.status.as_u16()).collect();
        statuses.sort_unstable();
        assert_eq!(statuses, [201, 409, 409]);
        let created = sent.iter().find(|answer| answer.status == 201).unwrap().json();
        assert_eq!(created, json!({ "story": story(&id(1), json!({ "created_at": START })) }));
        add(&server, story(&upper, json!({}))).expect_error(409, "story_exists").await;
    }

    async fn lists_the_newest_stories_and_those_of_one_account(server: TestServer) {
        let accounts = [
            json!({}),
            json!({ "account_type": null, "account_uuid": null, "title": "Dawn" }),
            json!({ "account_type": "clan" }),
        ];
        for (n, account) in accounts.into_iter().enumerate() {
            add(&server, story(&id(n as u32 + 1), account)).expect(201).await;
            server.clock.set(server.state.now().plus_days(1));
        }
        assert_eq!(listed(&server, "/api/mcstory/stories?limit=2").await, [3, 2]);
        assert_eq!(listed(&server, STORIES).await, [3, 2, 1]);
        assert_eq!(listed(&server, &format!("/api/mcstory/accounts/player/{PLAYER}/stories")).await, [1]);
        // The same UUID under another type is another account.
        assert_eq!(listed(&server, &format!("/api/mcstory/accounts/clan/{PLAYER}/stories")).await, [3]);
    }

    async fn reads_one_story_and_updates_it_in_place(server: TestServer) {
        add(&server, story(&id(1), json!({}))).expect(201).await;
        let path = format!("{STORIES}/{}", id(1));
        let read = server.get(&path).with_master_key().expect(200).await;
        assert_eq!(read, json!({ "story": story(&id(1), json!({ "created_at": START })) }));

        server.clock.set(Timestamp::parse("2026-03-01T00:00:00Z").unwrap());
        for (kind, uuid) in [(json!("clan"), json!(OTHER)), (Value::Null, Value::Null)] {
            let edit = json!({
                "title": "The Return", "content": "He came back twice.", "account_type": kind, "account_uuid": uuid,
                "source": "mcstory",
            });
            let updated = server.put(&path).with_master_key().json(edit.clone()).expect(200).await;
            let mut expected = edit;
            expected["id"] = json!(id(1));
            expected["created_at"] = json!(START);
            assert_eq!(updated["story"], expected);
            assert_eq!(server.get(&path).with_master_key().expect(200).await, updated);
        }
        assert_eq!(listed(&server, STORIES).await, [1]);
    }

    async fn answers_404_for_a_missing_story_and_never_creates_one_on_update(server: TestServer) {
        let path = format!("{STORIES}/{}", id(1));
        server.get(&path).with_master_key().expect_error(404, "story_not_found").await;
        let edit = json!({ "title": "X", "content": "Y", "source": "z" });
        let put = |path: &str, edit: Value| server.put(path).with_master_key().json(edit);
        put(&path, edit.clone()).expect_error(404, "story_not_found").await;
        assert!(listed(&server, STORIES).await.is_empty());
        put("/api/mcstory/stories/not-a-uuid", edit).expect_error(400, "invalid_uuid").await;
        let half = json!({ "title": "X", "content": "Y", "source": "z", "account_type": "clan" });
        put(&path, half).expect_error(400, "validation_failed").await;
    }

    async fn deletes_a_story_and_renames_and_deletes_an_achievement(server: TestServer) {
        add(&server, story(&id(1), json!({}))).expect(201).await;
        let path = format!("{STORIES}/{}", id(1));
        server.delete(&path).with_master_key().expect(204).await;
        server.delete(&path).with_master_key().expect_error(404, "story_not_found").await;

        let (player, clan) = (format!("player/{PLAYER}"), format!("clan/{PLAYER}"));
        award(&server, &player, "gatebreaker", "Gatebreaker").expect(201).await;
        let joined = award(&server, &clan, "gatebreaker", "Other").expect(201).await;
        assert_eq!(joined["achievement"]["title"], "Gatebreaker");

        let definition = "/api/mcstory/achievements/gatebreaker";
        let rename = json!({ "title": "Gate Breaker" });
        server.put(definition).with_master_key().json(rename.clone()).expect(204).await;
        let held = server.get(&format!("/api/mcstory/accounts/{clan}/achievements")).with_master_key().expect(200).await;
        assert_eq!(held["achievements"][0]["title"], "Gate Breaker");
        assert_eq!(held["achievements"][0]["description"], "Returned from the Nether alive.");

        server.delete(definition).with_master_key().expect(204).await;
        let held = server.get(&format!("/api/mcstory/accounts/{player}/achievements")).with_master_key().expect(200).await;
        assert_eq!(held["achievements"], json!([]));
        server.delete(definition).with_master_key().expect_error(404, "achievement_not_found").await;
        server.put(definition).with_master_key().json(rename).expect_error(404, "achievement_not_found").await;
    }

    async fn awards_an_achievement_once_per_account(server: TestServer) {
        let (player, clan) = (format!("player/{PLAYER}"), format!("clan/{PLAYER}"));
        let gatebreaker = json!({
            "account_type": "player", "account_uuid": PLAYER, "achievement_key": "gatebreaker", "title": "Gatebreaker",
            "description": "Returned from the Nether alive.", "source": "minecraft", "awarded_at": START,
        });
        let first = award(&server, &player, "gatebreaker", "Gatebreaker").expect(201).await;
        assert_eq!(first, json!({ "awarded": true, "achievement": gatebreaker }));
        server.clock.set(server.state.now().plus_days(31));
        let repeat = award(&server, &player, "gatebreaker", "Renamed").expect(200).await;
        assert_eq!(repeat, json!({ "awarded": false, "achievement": gatebreaker }));

        award(&server, &player, "first_night", "First Night").expect(201).await;
        // A clan with the same UUID holds its own award.
        award(&server, &clan, "gatebreaker", "Gatebreaker").expect(201).await;
        let list = |account: String| {
            let request = server.get(&format!("/api/mcstory/accounts/{account}/achievements")).with_master_key();
            async move { request.expect(200).await["achievements"].clone() }
        };
        let all = list(player).await;
        let keys: Vec<_> = all.as_array().unwrap().iter().map(|row| &row["achievement_key"]).collect();
        assert_eq!(keys, ["gatebreaker", "first_night"]);
        assert_eq!(list(format!("player/{OTHER}")).await, json!([]));
    }
}
