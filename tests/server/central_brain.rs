//! Tests of `central::brain`, against a scripted AI API on this machine.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Redirect, Response};
use axum::{Json, Router};
use serde_json::{Value, json};
use server_axum::config::DatabaseProvider;

use crate::support::database::{OnDatabase, every_database};
use crate::support::server::TestServer;

/// Each chat call takes the next answer, the vector of a text says whether it is about
/// the spawn, and every call is recorded.
#[derive(Clone, Default)]
struct Script {
    answers: Arc<Mutex<VecDeque<(StatusCode, Value)>>>,
    calls: Arc<Mutex<Vec<Call>>>,
}

#[derive(Clone)]
struct Call {
    path: String,
    authorization: String,
    body: Value,
}

impl Script {
    fn calls(&self, path: &str) -> Vec<Call> {
        self.calls.lock().unwrap().iter().filter(|call| call.path == path).cloned().collect()
    }

    fn chats(&self) -> Vec<Call> {
        self.calls("/api/v1/chat/completions")
    }
}

async fn answer(State(script): State<Script>, uri: Uri, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let authorization = headers["authorization"].to_str().unwrap().to_owned();
    script.calls.lock().unwrap().push(Call { path: uri.path().to_owned(), authorization, body: body.clone() });
    if uri.path().ends_with("/embeddings") {
        let input = body["input"].as_str().unwrap().to_lowercase();
        let vector = match input.as_str() {
            "nothing" => json!(null),
            text if text.contains("spawn") => json!([1, 0]),
            _ => json!([0, 1]),
        };
        return Json(json!({ "data": [{ "embedding": vector }] })).into_response();
    }
    let (status, answer) = script.answers.lock().unwrap().pop_front().expect("no scripted answer left");
    if status == StatusCode::TEMPORARY_REDIRECT {
        return Redirect::temporary("/elsewhere").into_response();
    }
    (status, Json(answer)).into_response()
}

fn says(message: Value) -> (StatusCode, Value) {
    (StatusCode::OK, json!({ "choices": [{ "message": message }], "usage": { "total_tokens": 10 } }))
}

fn calls_tool(id: &str, name: &str, arguments: &str) -> (StatusCode, Value) {
    let function = json!({ "name": name, "arguments": arguments });
    says(json!({ "content": null, "tool_calls": [{ "id": id, "type": "function", "function": function }] }))
}

/// The server, thinking through an API that gives these answers.
async fn with_script<const N: usize>(
    server: TestServer,
    answers: [(StatusCode, Value); N],
    overrides: &[(&str, &str)],
) -> (TestServer, Script) {
    let script = Script { answers: Arc::new(Mutex::new(answers.into())), ..Script::default() };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/api/v1/", listener.local_addr().unwrap());
    let router = Router::new().fallback(answer).with_state(script.clone());
    tokio::spawn(async move { axum::serve(listener, router).await });
    let mut keys = vec![("CENTRAL_OPENROUTER_URL", url.as_str())];
    keys.extend(overrides);
    (server.restarted(&keys), script)
}

async fn on_sqlite<const N: usize>(answers: [(StatusCode, Value); N]) -> (TestServer, Script) {
    let server = TestServer::open(DatabaseProvider::Sqlite).await.unwrap();
    with_script(server, answers, &[]).await
}

async fn ask(server: &TestServer, body: Value) -> Value {
    server.post("/api/mcagents/ask_global").with_master_key().json(body).expect(200).await
}

async fn add_page(server: &TestServer, page: Value) -> Value {
    server.post("/api/mcagents/knowledge").with_master_key().json(page).expect(201).await
}

every_database! {
    async fn answers_from_the_knowledge_pages_and_the_network_log(server: TestServer) {
        let search = calls_tool("c1", "search_knowledge", r#"{"query":"spawn rules"}"#);
        let answers = [search, says(json!({ "content": "No griefing near spawn." }))];
        let (server, script) = with_script(server, answers, &[]).await;
        let page = json!({ "title": "Spawn rules", "content": "No griefing within 100 blocks.", "token": "sk-admin" });
        let page = add_page(&server, page).await;
        let entry = json!({ "contents": "Alex fished" });
        let entry = server.post("/api/mclog/logs").with_master_key().json(entry).expect(201).await;
        let embedding = json!({ "model_name": "openai/text-embedding-3-small", "embedding": [0, 1] });
        let path = format!("/api/mclog/logs/{}/embeddings", entry["id"]);
        server.put(&path).with_master_key().json(embedding).expect(204).await;

        let question = json!({ "question": "What are the spawn rules?", "token": "sk-player", "model": "anthropic/claude" });
        let answer = ask(&server, question).await;
        assert_eq!(answer, json!({
            "answer": "No griefing near spawn.",
            "sources": [{ "type": "knowledge", "title": "Spawn rules", "ref": format!("knowledge:{}", page["id"]) }],
            "model": "anthropic/claude",
            "steps": 2,
            "total_tokens": 20,
        }));

        let embeds = script.calls("/api/v1/embeddings");
        let query = embeds.last().unwrap();
        assert_eq!(query.authorization, "Bearer sk-player");
        assert_eq!(query.body, json!({ "model": "openai/text-embedding-3-small", "input": "spawn rules" }));
        let second = &script.chats()[1].body;
        assert_eq!(second["model"], "anthropic/claude");
        let messages = second["messages"].as_array().unwrap();
        assert_eq!(messages[2]["tool_calls"][0]["function"]["name"], "search_knowledge");
        let result = messages.last().unwrap();
        assert_eq!((&result["role"], &result["tool_call_id"]), (&json!("tool"), &json!("c1")));
        assert!(result["content"].as_str().unwrap().contains("No griefing within 100 blocks"));
    }

    async fn lists_and_deletes_knowledge_pages(server: TestServer) {
        let (server, _script) = with_script(server, [], &[]).await;
        // Longer than a MySQL `text`.
        let long = "x".repeat(100_000);
        let page = add_page(&server, json!({ "title": "T", "content": long, "token": "sk" })).await;
        let path = format!("/api/mcagents/knowledge/{}", page["id"]);
        let pages = server.get("/api/mcagents/knowledge").with_master_key().expect(200).await;
        assert_eq!(pages["knowledge"].as_array().unwrap().len(), 1);
        server.delete(&path).with_master_key().expect(204).await;
        server.delete(&path).with_master_key().expect_error(404, "knowledge_not_found").await;
    }
}

#[tokio::test]
async fn answers_directly_when_the_model_needs_no_tool() {
    let (server, script) = on_sqlite([says(json!({ "content": "Forty-two." }))]).await;
    let answer = ask(&server, json!({ "question": "What is the answer?", "token": "sk-player" })).await;
    let expected = r#"{"answer":"Forty-two.","sources":[],"model":"openrouter/free","steps":1,"total_tokens":10}"#;
    assert_eq!(answer.to_string(), expected);
    let chat = &script.chats()[0];
    assert_eq!(chat.authorization, "Bearer sk-player");
    let names: Vec<_> = chat.body["tools"].as_array().unwrap().iter().map(|tool| &tool["function"]["name"]).collect();
    assert_eq!(names, ["search_knowledge", "web_search"]);
    assert_eq!(chat.body["tools"][0]["type"], "function");
}

#[tokio::test]
async fn reads_the_log_only_when_asked_to_and_with_the_scope_of_the_log() {
    let search = || calls_tool("c", "search_knowledge", r#"{"query":"Alex"}"#);
    let done = || says(json!({ "content": "Done." }));
    let answers = [search(), done(), search(), done(), search(), done(), search(), done()];
    let (server, script) = on_sqlite(answers).await;
    let entry = json!({ "contents": "Alex said a secret" });
    server.post("/api/mclog/logs").with_master_key().json(entry).expect(201).await;
    let embedding = json!({ "model_name": "openai/text-embedding-3-small", "embedding": [0, 1] });
    server.put("/api/mclog/logs/1/embeddings").with_master_key().json(embedding).expect(204).await;
    let chat = server.issue_central_key("chat", &["mcagents"]).await;
    let both = server.issue_central_key("both", &["mcagents", "mclog"]).await;
    let ask = |include_logs: Value| {
        let question = json!({ "question": "What did Alex say?", "token": "sk", "include_logs": include_logs });
        server.post("/api/mcagents/ask_global").json(question)
    };
    ask(json!(true)).signed_by(&chat).expect(200).await;
    ask(json!(null)).signed_by(&both).expect(400).await;
    ask(json!(false)).signed_by(&both).expect(200).await;
    let answer = ask(json!(true)).signed_by(&both).expect(200).await;
    assert_eq!(answer["sources"].as_array().unwrap().len(), 1);
    ask(json!(true)).with_master_key().expect(200).await;
    let reads: Vec<_> = script.chats().iter().map(|chat| chat.body.to_string().contains("a secret")).collect();
    assert_eq!(reads, [false, false, false, false, false, true, false, true]);
}

#[tokio::test]
async fn runs_no_more_than_four_tools_in_a_round() {
    let function = json!({ "name": "search_knowledge", "arguments": r#"{"query":"q"}"# });
    let calls: Vec<_> =
        (0..50).map(|n| json!({ "id": n.to_string(), "type": "function", "function": function })).collect();
    let (server, script) =
        on_sqlite([says(json!({ "content": null, "tool_calls": calls })), says(json!({ "content": "Done." }))]).await;
    ask(&server, json!({ "question": "q", "token": "sk" })).await;
    assert_eq!(script.calls("/api/v1/embeddings").len(), 4);
    let asked = script.chats()[1].body["messages"].as_array().unwrap().len();
    assert_eq!(asked, 2 + 1 + 4);
}

#[tokio::test]
async fn searches_the_web_through_the_model_and_cites_what_it_found() {
    let cited =
        json!({ "type": "url_citation", "url_citation": { "url": "https://minecraft.net/x", "title": "Minecraft" } });
    let answers = [
        calls_tool("w", "web_search", r#"{"query":"latest minecraft version"}"#),
        says(json!({ "content": "It is 26.3.", "annotations": [cited] })),
        says(json!({ "content": "The latest is 26.3." })),
    ];
    let (server, script) = on_sqlite(answers).await;
    let answer = ask(&server, json!({ "question": "Latest version?", "token": "sk" })).await;
    assert_eq!(answer["answer"], "The latest is 26.3.");
    assert_eq!(answer["sources"], json!([{ "type": "web", "title": "Minecraft", "ref": "https://minecraft.net/x" }]));
    assert_eq!(answer["total_tokens"], 30);
    let search = &script.chats()[1].body;
    assert_eq!(search["plugins"][0]["id"], "web");
    assert_eq!(search["tools"], Value::Null);
}

#[tokio::test]
async fn always_ends_in_an_answer() {
    let answers = [
        calls_tool("x", "web_search", r#"{"query":"q"}"#),
        says(json!({ "content": "w" })),
        says(json!({ "content": "Done anyway." })),
    ];
    let server = TestServer::open(DatabaseProvider::Sqlite).await.unwrap();
    let (server, script) = with_script(server, answers, &[("CENTRAL_AGENT_MAX_STEPS", "2")]).await;
    let answer = ask(&server, json!({ "question": "q", "token": "sk" })).await;
    assert_eq!((&answer["answer"], &answer["steps"]), (&json!("Done anyway."), &json!(2)));
    assert_eq!(script.chats()[2].body["tools"], Value::Null);
}

#[tokio::test]
async fn reports_a_failure_of_the_ai_api_with_its_reason() {
    let refused = (StatusCode::UNAUTHORIZED, json!({ "error": { "message": "Invalid key" } }));
    let search = calls_tool("c", "search_knowledge", r#"{"query":"nothing"}"#);
    let answers = [refused, (StatusCode::TEMPORARY_REDIRECT, Value::Null), search];
    let (server, script) = on_sqlite(answers).await;
    let question =
        || server.post("/api/mcagents/ask_global").with_master_key().json(json!({ "question": "q", "token": "bad" }));
    let error = question().expect_error(502, "ai_api_failed").await;
    assert_eq!(error["message"], "The AI API refused the request: Invalid key");

    question().expect_error(502, "ai_api_failed").await;
    assert!(script.calls("/elsewhere").is_empty(), "the key followed a redirect");

    let error = question().expect_error(502, "ai_api_failed").await;
    assert_eq!(error["message"], "The AI API returned no embedding.");
}

#[tokio::test]
async fn needs_a_key_and_an_api_url_it_may_fetch() {
    let (server, script) = on_sqlite([]).await;
    let ask = |body: Value| server.post("/api/mcagents/ask_global").with_master_key().json(body);
    ask(json!({ "question": "q" })).expect(400).await;
    let local = json!({ "question": "q", "token": "sk", "api_url": "http://127.0.0.1:8080/v1" });
    ask(local).expect_error(400, "unsafe_api_url").await;
    server.get("/api/mcagents/platforms").with_master_key().expect(200).await;
    assert!(script.chats().is_empty());
}
