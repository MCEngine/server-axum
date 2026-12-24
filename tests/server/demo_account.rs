//! Tests of the demo account.

use serde_json::json;
use server_axum::modules::auth::{AuthService, Device, seed_demo_account};
use server_axum::util::logger::LogLevel;

use crate::support::server::{PASSWORD, TestServer};

const DEMO: &[(&str, &str)] = &[
    ("DEMO_ACCOUNT_ENABLED", "true"),
    ("DEMO_ACCOUNT_HANDLE", "demo"),
    ("DEMO_ACCOUNT_EMAIL", "demo@example.test"),
    ("DEMO_ACCOUNT_PASSWORD", "a-demo-password"),
];

async fn can_sign_in(server: &TestServer) -> bool {
    let auth = server.service::<AuthService>();
    auth.login("demo@example.test", "a-demo-password", Device::default()).await.is_ok()
}

#[tokio::test]
async fn creates_nothing_when_it_is_off() {
    let server = TestServer::with(&[("DEMO_ACCOUNT_ENABLED", "false")]).await;
    seed_demo_account(&server.state).await;
    assert!(server.state.logger.lines().is_empty());
    assert!(!can_sign_in(&server).await);
    assert_eq!(server.get("/api/v1/meta").expect(200).await, json!({ "demo_account": null }));
}

#[tokio::test]
async fn creates_an_account_once_and_warns_every_time() {
    let server = TestServer::with(DEMO).await;
    seed_demo_account(&server.state).await;
    seed_demo_account(&server.state).await;
    assert!(can_sign_in(&server).await);
    let lines = server.state.logger.lines();
    let warnings: Vec<_> = lines.iter().filter(|line| line.level == LogLevel::Warn).map(|line| &line.message).collect();
    assert_eq!(warnings, ["demo account enabled", "demo account enabled"]);
    assert_eq!(
        server.get("/api/v1/meta").expect(200).await,
        json!({ "demo_account": { "email": "demo@example.test", "password": "a-demo-password" } })
    );
}

#[tokio::test]
async fn signs_in_like_any_account_and_changes_nothing_for_others() {
    let server = TestServer::with(DEMO).await;
    seed_demo_account(&server.state).await;
    let demo = json!({ "email": "demo@example.test", "password": "a-demo-password" });
    let session = server.post("/api/v1/auth/login").json(demo).expect(200).await;
    let me = server.get("/api/v1/me").bearer(session["access_token"].as_str().unwrap()).expect(200).await;
    assert_eq!(me["handle"], "demo");

    let alice = json!({ "handle": "alice", "displayName": "A", "email": "a@example.com", "password": PASSWORD });
    server.post("/api/v1/auth/register").json(alice).expect(201).await;
    let login = json!({ "email": "a@example.com", "password": PASSWORD });
    server.post("/api/v1/auth/login").json(login).expect(200).await;
}

#[tokio::test]
async fn never_stops_the_start() {
    // `new` is reserved, so this account cannot be created.
    let server = TestServer::with(&[DEMO, &[("DEMO_ACCOUNT_HANDLE", "new")]].concat()).await;
    seed_demo_account(&server.state).await;
    assert!(!can_sign_in(&server).await);
}
