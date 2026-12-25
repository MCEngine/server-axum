//! What every answer has in common, and the health routes.

use serde_json::json;

use crate::support::server::TestServer;

#[tokio::test]
async fn answers_an_unknown_route_as_documented() {
    let server = TestServer::with(&[]).await;
    let body = json!({ "error": { "code": "route_not_found", "message": "No such route." } });
    assert_eq!(server.get("/api/v1/nope").expect(404).await, body);
    assert_eq!(server.post("/health").expect(404).await, body);
    // A slash at the end finds the route.
    server.get("/health/").expect(200).await;
}

#[tokio::test]
async fn refuses_a_body_that_is_no_json_or_too_large() {
    let server = TestServer::with(&[]).await;
    let broken = server.post("/api/v1/auth/login").bytes("application/json", "{\"unterminated\":");
    broken.expect_error(400, "malformed_json").await;

    let send = |path: &str, megabytes: usize| {
        let body = format!("{{\"contents\":\"{}\"}}", "x".repeat(megabytes * 1024 * 1024));
        server.post(path).with_master_key().bytes("application/json", body)
    };
    send("/api/v1/auth/login", 2).expect_error(413, "payload_too_large").await;
    // A stranger is refused before the body is looked at.
    send("/api/v1/news", 2).expect_error(401, "unauthorized").await;
    send("/api/mclog/logs", 32).expect_error(400, "validation_failed").await;
    send("/api/mclog/logs", 65).expect_error(413, "payload_too_large").await;
}

#[tokio::test]
async fn gives_a_request_an_id_and_keeps_a_safe_one() {
    let server = TestServer::with(&[]).await;
    let id = |answer: crate::support::server::Answer| answer.header("x-request-id").unwrap().to_owned();
    let sent = |value: &str| server.get("/health").header("x-request-id", value).send();
    assert_eq!(id(server.get("/health").send().await).len(), 36);
    assert_eq!(id(sent("lb-abc123").await), "lb-abc123");
    for unsafe_id in ["a b\"c", &"x".repeat(500)] {
        assert_eq!(id(sent(unsafe_id).await).len(), 36);
    }
}

#[tokio::test]
async fn answers_what_changed_once() {
    let server = TestServer::with(&[]).await;
    let first = server.get("/health").send().await;
    assert_eq!(first.header("content-type"), Some("application/json; charset=utf-8"));
    let again = server.get("/health").header("if-none-match", first.header("etag").unwrap()).send().await;
    assert_eq!((again.status.as_u16(), again.body.len()), (304, 0));
}

#[tokio::test]
async fn tells_a_dead_database_from_a_dead_process() {
    let server = TestServer::with(&[]).await;
    let ready = server.get("/health/ready").expect(200).await;
    assert_eq!(ready, json!({ "status": "ready", "checks": [{ "name": "database", "ok": true }] }));

    server.state.db.close().await;
    assert_eq!(server.get("/health").expect(200).await, json!({ "status": "ok" }));
    let ready = server.get("/health/ready").expect(503).await;
    assert_eq!(ready["status"], "not_ready");
    assert_eq!(ready["checks"], json!([{ "name": "database", "ok": false }]));

    // An unexpected failure tells the caller nothing, and the log everything.
    let error = server.get("/api/v1/news").expect_error(500, "internal_error").await;
    assert_eq!(error["message"], "Something went wrong.");
    assert!(server.state.logger.lines().iter().any(|line| line.fields.to_string().contains("closed")));
}
