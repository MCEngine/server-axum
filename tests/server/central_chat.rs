//! Tests of the MCAgentsChat routes under `/api/mcagents-chat`.

use serde_json::json;

use crate::support::database::every_database;
use crate::support::server::{START, TestServer};

const ID: &str = "11111111-2222-3333-4444-555555555555";
const PATH: &str = "/api/mcagents-chat/sessions/11111111-2222-3333-4444-555555555555";

#[tokio::test]
async fn refuses_a_turn_of_nobody() {
    let server = TestServer::with(&[]).await;
    let body =
        json!({ "plugin": "MCAgentsChat", "turns": [{ "role": "user", "content": "hi" }, { "role": "system" }] });
    let error = server.put(PATH).with_master_key().json(body).expect_error(400, "validation_failed").await;
    assert_eq!(
        error["details"]["issues"],
        json!([
            { "path": "turns.1.role", "message": "Invalid enum value. Expected 'user' | 'assistant', received 'system'" },
            { "path": "turns.1.content", "message": "Required" },
        ])
    );
    let nobody = server.put("/api/mcagents-chat/sessions/steve").with_master_key();
    nobody.json(json!({ "plugin": "MCPass" })).expect_error(400, "invalid_uuid").await;
}

every_database! {
    async fn keeps_a_session_for_the_next_server(server: TestServer) {
        server.get(PATH).with_master_key().expect_error(404, "session_not_found").await;
        // More than the 1 MB of the other families, and than a MySQL `text`.
        let long = "é".repeat(1024 * 1024);
        let turns = json!([{ "role": "user", "content": "hi" }, { "role": "assistant", "content": long }]);
        let body = json!({ "plugin": "MCAgentsChat", "model_id": "openrouter/free", "turns": turns, "total_tokens": 12 });
        server.put(PATH).with_master_key().json(body).expect(204).await;
        assert_eq!(server.get(PATH).with_master_key().expect(200).await, json!({
            "session_id": ID, "plugin": "MCAgentsChat", "model_id": "openrouter/free", "turns": turns, "total_tokens": 12,
            "updated_at": START,
        }));

        // Everything but the plugin has a default, and a save replaces the whole session.
        server.put(PATH).with_master_key().json(json!({ "plugin": "MCPass" })).expect(204).await;
        assert_eq!(server.get(PATH).with_master_key().expect(200).await, json!({
            "session_id": ID, "plugin": "MCPass", "model_id": "", "turns": [], "total_tokens": 0, "updated_at": START,
        }));
        for _ in 0..2 {
            server.delete(PATH).with_master_key().expect(204).await;
        }
        server.get(PATH).with_master_key().expect_error(404, "session_not_found").await;
    }
}
