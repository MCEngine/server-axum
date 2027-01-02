//! Tests of `central::mcquest`, as `CentralQuestStore` of the plugin calls it.

use futures_util::future::join_all;
use serde_json::json;

use crate::support::database::every_database;
use crate::support::server::TestServer;

const QUEST: &str = "/api/mcquest/quests/zombies";
const STEVE: &str = "11111111-2222-3333-4444-00000000000a";
const ALEX: &str = "11111111-2222-3333-4444-00000000000b";
const ZOE: &str = "11111111-2222-3333-4444-00000000000c";

async fn claim(server: &TestServer, player: &str) -> bool {
    let body = json!({ "scope": "", "player": player, "max": 2 });
    let answer = server.post(&format!("{QUEST}/places")).with_master_key().json(body).expect(200).await;
    answer["claimed"].as_bool().expect("a flag")
}

every_database! {
    async fn keeps_quests_and_progress(server: TestServer) {
        let quest = json!({ "definition": "{\"id\":\"zombies\"}" });
        server.put(QUEST).with_master_key().json(quest.clone()).expect(204).await;
        server.put(QUEST).with_master_key().json(quest).expect(204).await;
        let all = server.get("/api/mcquest/quests").with_master_key().expect(200).await;
        assert_eq!(all["quests"].as_array().map(Vec::len), Some(1));

        let path = format!("/api/mcquest/players/{STEVE}/progress");
        let mut row = json!({ "scope": "", "period": "2027-01-02", "status": "ACTIVE", "count": 1,
            "attempts": 1, "successes": 0, "deadline": 1_800_000_000_000_i64, "startedAt": 1_700_000_000_000_i64 });
        server.put(&format!("{path}/zombies")).with_master_key().json(row.clone()).expect(204).await;
        server.put(&format!("{path}/zombies")).with_master_key().json(row.clone()).expect(204).await;
        row["questId"] = json!("zombies");
        let read = server.get(&path).with_master_key().expect(200).await;
        assert_eq!(read["rows"], json!([row]));

        server.delete(QUEST).with_master_key().expect(204).await;
        server.delete(QUEST).with_master_key().expect(404).await;
        assert_eq!(server.get(&path).with_master_key().expect(200).await["rows"], json!([]));
    }

    async fn keeps_every_clear(server: TestServer) {
        // No period, as a quest that never resets sends it.
        let clear = json!({ "scope": "", "period": "", "startedAt": 1, "endedAt": 2 });
        let path = format!("/api/mcquest/players/{STEVE}/clears/zombies");
        server.post(&path).with_master_key().json(clear.clone()).expect(204).await;
        server.post(&path).with_master_key().json(clear).expect(204).await;
        server.post(&path).with_master_key().json(json!({ "scope": "" })).expect(400).await;
    }

    async fn gives_only_so_many_places(server: TestServer) {
        let claims = join_all([STEVE, ALEX, ZOE].map(|player| claim(&server, player))).await;
        assert_eq!(claims.iter().filter(|claimed| **claimed).count(), 2);
        let winner = [STEVE, ALEX, ZOE][claims.iter().position(|claimed| *claimed).expect("a winner")];
        assert!(claim(&server, winner).await);
        let taken = server.get(&format!("{QUEST}/places?scope=")).with_master_key().expect(200).await;
        assert_eq!(taken["taken"], json!(2));
    }
}
