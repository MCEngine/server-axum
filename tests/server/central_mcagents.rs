//! Tests of the MCAgents routes under `/api/mcagents`.

use futures_util::future::join_all;
use serde_json::{Value, json};

use crate::support::database::every_database;
use crate::support::server::{START, TestServer};

const ACCOUNT: &str = "11111111-2222-3333-4444-555555555555";
/// The account in a query string.
const OWNER: &str = "account_type=player&account_uuid=11111111-2222-3333-4444-555555555555";

/// A body with the account in it.
fn of_player(rest: Value) -> Value {
    let mut body = json!({ "account_type": "player", "account_uuid": ACCOUNT });
    body.as_object_mut().unwrap().extend(rest.as_object().unwrap().clone());
    body
}

async fn get(server: &TestServer, path: &str) -> Value {
    server.get(&format!("/api/mcagents/{path}")).with_master_key().expect(200).await
}

async fn missing(server: &TestServer, path: &str, code: &str) {
    server.get(&format!("/api/mcagents/{path}")).with_master_key().expect_error(404, code).await;
}

async fn post(server: &TestServer, path: &str, body: Value, status: u16) -> Value {
    server.post(&format!("/api/mcagents/{path}")).with_master_key().json(body).expect(status).await
}

async fn add_platform(server: &TestServer, url: &str) -> Value {
    post(server, "platforms", json!({ "display_name": "openrouter", "url": url }), 200).await
}

#[tokio::test]
async fn reads_the_number_of_a_platform_as_a_number_or_a_text() {
    let server = TestServer::with(&[]).await;
    add_platform(&server, "https://openrouter.ai/api/v1").await;
    for platform_id in [json!(1), json!("1")] {
        post(&server, "models", json!({ "platform_id": platform_id, "model_id": "a/b" }), 200).await;
    }
    let issue = |error: Value| error["details"]["issues"][0].clone();
    for (path, message) in [
        ("platforms/0", "Number must be greater than 0"),
        ("platforms/x", "Expected number, received nan"),
        ("platforms/1.5", "Expected integer, received float"),
    ] {
        let error = server.get(&format!("/api/mcagents/{path}")).with_master_key();
        let error = error.expect_error(400, "validation_failed").await;
        assert_eq!(issue(error), json!({ "path": "", "message": message }));
    }
    let error = server.get("/api/mcagents/models").with_master_key().expect_error(400, "validation_failed").await;
    assert_eq!(issue(error), json!({ "path": "platform_id", "message": "Expected number, received nan" }));
}

every_database! {
    async fn finds_the_platform_a_second_server_asks_for(server: TestServer) {
        let urls = ["https://a.example/v1", "https://a.example/v1", "https://a.example/v1"];
        let asked = join_all(urls.map(|url| add_platform(&server, url))).await;
        let again = add_platform(&server, "https://example.com/v1").await;
        assert_eq!(asked, vec![again.clone(); 3]);
        assert_eq!(again, json!({
            "id": again["id"], "display_name": "openrouter", "url": "https://a.example/v1",
            "created_at": START, "updated_at": START,
        }));
        assert_eq!(get(&server, "platforms").await, json!([again]));
        assert_eq!(get(&server, &format!("platforms/{}", again["id"])).await, again);
        missing(&server, "platforms/99", "platform_not_found").await;
    }

    async fn registers_a_model_once_and_finds_it(server: TestServer) {
        add_platform(&server, "https://openrouter.ai/api/v1").await;
        let model = json!({ "platform_id": 1, "model_id": "openrouter/free", "created_at": START, "updated_at": START });
        for _ in 0..2 {
            let body = json!({ "platform_id": 1, "model_id": "openrouter/free" });
            assert_eq!(post(&server, "models", body, 200).await, model);
        }
        assert_eq!(get(&server, "models?platform_id=1").await, json!([model]));
        assert_eq!(get(&server, "models/find?platform_id=1&model_id=openrouter%2Ffree").await, model);
        missing(&server, "models/find?platform_id=1&model_id=x%2Fy", "model_not_found").await;
        let error = post(&server, "models", json!({ "platform_id": 42, "model_id": "x/y" }), 404).await;
        assert_eq!(error["error"]["message"], "No platform 42.");
    }

    async fn removes_a_model_that_no_conversation_names(server: TestServer) {
        add_platform(&server, "https://openrouter.ai/api/v1").await;
        for model in ["a/used", "a/free"] {
            post(&server, "models", json!({ "platform_id": 1, "model_id": model }), 200).await;
            let chosen = of_player(json!({ "platform_id": 1, "model_id": model }));
            post(&server, "sessions", chosen, 204).await;
        }
        let talk = json!({ "platform_id": 1, "model_id": "a/used", "chat_history": "x", "token_total_usage": 1 });
        post(&server, "logs", of_player(talk), 201).await;
        let remove = |model: &str| {
            server.delete(&format!("/api/mcagents/models?platform_id=1&model_id={model}")).with_master_key()
        };
        remove("a%2Fused").expect_error(409, "model_in_use").await;
        remove("a%2Ffree").expect(204).await;
        remove("a%2Ffree").expect_error(404, "model_not_found").await;
        missing(&server, &format!("sessions?{OWNER}"), "session_not_found").await;
    }

    async fn stores_replaces_and_deletes_an_account_key(server: TestServer) {
        add_platform(&server, "https://openrouter.ai/api/v1").await;
        for token in ["enc:1", "enc:2"] {
            let saved = post(&server, "accounts", of_player(json!({ "platform_id": 1, "token": token })), 200).await;
            assert_eq!(saved, of_player(json!({
                "platform_id": 1, "token": token, "created_at": START, "updated_at": START,
            })));
        }
        let path = format!("accounts?{OWNER}&platform_id=1");
        assert_eq!(get(&server, &path).await["token"], "enc:2");
        for elsewhere in ["&platform_id=2", ""] {
            assert_eq!(get(&server, &path).await["token"], "enc:2");
            server.delete(&format!("/api/mcagents/accounts?{OWNER}{elsewhere}")).with_master_key().expect(204).await;
        }
        missing(&server, &path, "account_not_found").await;
        let nowhere = of_player(json!({ "platform_id": 9, "token": "x" }));
        assert_eq!(post(&server, "accounts", nowhere, 404).await["error"]["code"], "platform_not_found");
    }

    async fn keeps_one_selected_model_per_account(server: TestServer) {
        add_platform(&server, "https://openrouter.ai/api/v1").await;
        let path = format!("sessions?{OWNER}");
        missing(&server, &path, "session_not_found").await;
        post(&server, "sessions", of_player(json!({ "platform_id": 1, "model_id": "a/b" })), 204).await;
        server.clock.set(server.state.now().plus_days(1));
        post(&server, "sessions", of_player(json!({ "platform_id": 1, "model_id": "c/d" })), 204).await;
        assert_eq!(get(&server, &path).await, of_player(json!({
            "platform_id": 1, "model_id": "c/d", "created_at": START, "updated_at": "2026-01-02T00:00:00.000Z",
        })));
    }

    async fn keeps_one_mode_per_account(server: TestServer) {
        let path = format!("modes?{OWNER}");
        missing(&server, &path, "mode_not_found").await;
        for mode in ["manual", "agentic"] {
            post(&server, "modes", of_player(json!({ "agent_mode": mode })), 204).await;
        }
        assert_eq!(get(&server, &path).await["agent_mode"], "agentic");
        post(&server, "modes", of_player(json!({ "agent_mode": "root" })), 400).await;
    }

    async fn keeps_the_limits_of_an_account(server: TestServer) {
        let path = format!("limits?{OWNER}");
        assert_eq!(get(&server, &path).await, json!([]));
        for (name, amount) in [("slaves", 5), ("slaves", 0), ("iterations", 2_147_483_647)] {
            post(&server, "limits", of_player(json!({ "limit_name": name, "amount": amount })), 204).await;
        }
        assert_eq!(get(&server, &path).await, json!([
            { "limit_name": "iterations", "amount": 2_147_483_647 }, { "limit_name": "slaves", "amount": 0 },
        ]));
        post(&server, "limits", of_player(json!({ "limit_name": "tokens", "amount": 1 })), 400).await;
        post(&server, "limits", of_player(json!({ "limit_name": "slaves", "amount": -1 })), 400).await;
    }

    async fn numbers_logs_and_lists_the_newest_first(server: TestServer) {
        // The longest type a plugin may use, and a history a MySQL `text` cannot hold.
        let (clan, history) = ("c".repeat(50), "h".repeat(70_000));
        for n in 1..=3 {
            let added = post(&server, "logs", json!({
                "account_type": clan, "account_uuid": ACCOUNT, "platform_id": 1, "model_id": "a/b",
                "chat_history": history, "token_total_usage": n,
            }), 201).await;
            assert_eq!(added, json!({
                "id": n, "account_type": clan, "account_uuid": ACCOUNT, "platform_id": 1, "model_id": "a/b",
                "chat_history": history, "token_total_usage": n, "created_at": START,
            }));
        }
        let path = format!("logs?account_type={clan}&account_uuid={ACCOUNT}&limit=2");
        let logs = get(&server, &path).await;
        let ids: Vec<_> = logs.as_array().unwrap().iter().map(|log| &log["id"]).collect();
        assert_eq!(ids, [3, 2]);
        assert_eq!(get(&server, &format!("logs?{OWNER}")).await, json!([]));
    }

    async fn saves_a_prompt_once_edits_its_tools_and_deletes_it(server: TestServer) {
        let prompt = |tools: &str| of_player(json!({
            "prompt_id": "daily", "prompt": "Say hi", "tools": tools, "created_at": START, "updated_at": START,
        }));
        for text in ["Say hi", "Other"] {
            let saved = post(&server, "prompts", of_player(json!({ "prompt_id": "daily", "prompt": text })), 200).await;
            assert_eq!(saved, prompt(""));
        }
        let edit = |id: &str| {
            let body = of_player(json!({ "prompt_id": id, "tools": "a,b" }));
            server.put("/api/mcagents/prompts/tools").with_master_key().json(body)
        };
        assert_eq!(edit("daily").expect(200).await, prompt("a,b"));
        edit("nope").expect_error(404, "prompt_not_found").await;
        assert_eq!(get(&server, &format!("prompts?{OWNER}")).await, json!([prompt("a,b")]));

        let one = format!("{OWNER}&prompt_id=daily");
        assert_eq!(get(&server, &format!("prompts/find?{one}")).await, prompt("a,b"));
        let change = |id: &str| {
            let body = of_player(json!({ "prompt_id": id, "prompt": "new", "tools": "c" }));
            server.put("/api/mcagents/prompts").with_master_key().json(body)
        };
        assert_eq!(change("daily").expect(200).await["prompt"], "new");
        assert_eq!(get(&server, &format!("prompts/find?{one}")).await["tools"], "c");
        change("other").expect_error(404, "prompt_not_found").await;
        server.delete(&format!("/api/mcagents/prompts?{one}")).with_master_key().expect(204).await;
        missing(&server, &format!("prompts/find?{one}"), "prompt_not_found").await;
    }
}
