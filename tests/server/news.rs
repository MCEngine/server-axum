//! Tests of `news`.

use serde::Deserialize;
use serde_json::{Value, json};
use server_axum::db::sql;

use crate::support::database::every_database;
use crate::support::server::{Person, TestServer};

/// The server started again with `editor` and `second` on the list of authors.
async fn with_authors(server: TestServer) -> (TestServer, Person, Person) {
    let (editor, second) = (server.register("editor").await, server.register("second").await);
    let list = format!("{},{}", editor.id, second.id);
    (server.restarted(&[("NEWS_AUTHORS", &list)]), editor, second)
}

fn article(n: usize) -> Value {
    json!({
        "title": format!("Release {n}"),
        "summary": format!("What changed in {n}."),
        "body": format!("# Release {n}\n\nIt **shipped**."),
    })
}

/// The path of a new item.
async fn publish(server: &TestServer, author: &Person, n: usize) -> String {
    let created = server.post("/api/v1/news").by(author).json(article(n)).expect(201).await;
    format!("/api/v1/news/{}", created["id"].as_str().unwrap())
}

#[tokio::test]
async fn refuses_an_account_that_is_not_on_the_list() {
    let (server, ..) = with_authors(TestServer::with(&[]).await).await;
    let stranger = server.register("stranger").await;
    // The body is not looked at first, or a stranger would learn what one looks like.
    server.post("/api/v1/news").by(&stranger).json(json!({})).expect_error(403, "not_a_news_author").await;
    server.post("/api/v1/news").json(article(1)).expect_error(401, "unauthorized").await;
}

#[tokio::test]
async fn refuses_everyone_when_the_list_is_empty() {
    let server = TestServer::with(&[]).await;
    let someone = server.register("editor").await;
    server.post("/api/v1/news").by(&someone).json(article(1)).expect_error(403, "not_a_news_author").await;
}

#[tokio::test]
async fn stores_what_an_author_wrote() {
    let (server, editor, _) = with_authors(TestServer::with(&[]).await).await;
    let created = server.post("/api/v1/news").by(&editor).json(article(1)).expect(201).await;
    assert_eq!(created["body"], "# Release 1\n\nIt **shipped**.");
    assert_eq!(created["hidden"], false);
    assert_eq!(created["created_at"], "2026-01-01T00:00:00.000Z");
    assert_eq!(created["author"]["handle"], "editor");
    assert_eq!(created.get("hidden_at"), None);
}

#[tokio::test]
async fn names_every_field_that_is_wrong() {
    let (server, editor, _) = with_authors(TestServer::with(&[]).await).await;
    let body = json!({ "title": "  ", "summary": 1 });
    let error = server.post("/api/v1/news").by(&editor).json(body).expect_error(400, "validation_failed").await;
    let issues = json!([
        { "path": "title", "message": "String must contain at least 1 character(s)" },
        { "path": "summary", "message": "Expected string, received number" },
        { "path": "body", "message": "Required" },
    ]);
    assert_eq!(error["details"]["issues"], issues);
    server.get("/api/v1/news?limit=51").expect_error(400, "validation_failed").await;
}

#[tokio::test]
async fn pages_ten_at_a_time_with_the_newest_first() {
    let (server, editor, _) = with_authors(TestServer::with(&[]).await).await;
    for n in 1..=12 {
        publish(&server, &editor, n).await;
        // Ids sort by the wall clock, and two in one millisecond sort by chance.
        tokio::time::sleep(std::time::Duration::from_millis(2)).await;
    }
    let first = server.get("/api/v1/news").expect(200).await;
    assert_eq!(first["data"].as_array().unwrap().len(), 10);
    assert_eq!(first["data"][0]["title"], "Release 12");

    let cursor = first["next_cursor"].as_str().unwrap();
    let second = server.get(&format!("/api/v1/news?cursor={cursor}")).expect(200).await;
    assert_eq!(second["data"].as_array().unwrap().len(), 2);
    assert_eq!(second["data"][0]["title"], "Release 2");
    assert_eq!(second["next_cursor"], Value::Null);
}

every_database! {
    async fn shows_a_hidden_item_only_to_its_author_and_the_list(server: TestServer) {
        let (server, editor, _) = with_authors(server).await;
        let stranger = server.register("stranger").await;
        let path = publish(&server, &editor, 1).await;
        server.patch(&path).by(&editor).json(json!({ "hidden": true })).expect(200).await;

        for reader in [server.get(&path), server.get(&path).by(&stranger)] {
            reader.expect_error(404, "news_not_found").await;
        }
        assert_eq!(server.get("/api/v1/news").expect(200).await["data"], json!([]));

        let read = server.get(&path).by(&editor).expect(200).await;
        assert_eq!(read["hidden_at"], "2026-01-01T00:00:00.000Z");
        let listed = server.get("/api/v1/news").by(&editor).expect(200).await;
        assert_eq!(listed["data"].as_array().unwrap().len(), 1);
    }

    async fn is_its_authors_to_edit_hide_show_and_delete(server: TestServer) {
        let (server, editor, _) = with_authors(server).await;
        let path = publish(&server, &editor, 1).await;

        let edited = server.patch(&path).by(&editor).json(json!({ "title": "Corrected" })).expect(200).await;
        assert_eq!(edited["title"], "Corrected");
        assert_eq!(edited["body"], article(1)["body"]);
        server.patch(&path).by(&editor).json(json!({ "hidden": true })).expect(200).await;
        let shown = server.patch(&path).by(&editor).json(json!({ "hidden": false })).expect(200).await;
        assert_eq!(shown["hidden"], false);
        server.delete(&path).by(&editor).expect(204).await;
        server.get(&path).expect_error(404, "news_not_found").await;

        #[derive(Deserialize)]
        struct Event {
            action: String,
            metadata: String,
        }
        let events = sql("select action, metadata from audit_events where subject_type = 'news' order by id");
        let events: Vec<Event> = server.state.db.fetch_all(events).await.unwrap();
        let mut actions: Vec<_> = events.iter().map(|event| event.action.as_str()).collect();
        actions.sort_unstable(); // Ids of one millisecond sort by chance.
        assert_eq!(actions, ["news.created", "news.deleted", "news.edited", "news.hidden", "news.shown"]);
        assert!(events.iter().any(|event| event.metadata.contains("Release 1")));
    }
}

#[tokio::test]
async fn another_author_can_only_hide_an_item() {
    let (server, editor, second) = with_authors(TestServer::with(&[]).await).await;
    let path = publish(&server, &editor, 1).await;
    server.patch(&path).by(&second).json(json!({ "title": "x" })).expect_error(403, "not_the_author").await;
    server.delete(&path).by(&second).expect_error(403, "not_the_author").await;
    let both = json!({ "title": "x", "hidden": true });
    server.patch(&path).by(&second).json(both).expect_error(403, "not_the_author").await;
    server.patch(&path).by(&second).json(json!({ "hidden": true })).expect(200).await;
    server.patch(&path).by(&second).json(json!({ "hidden": false })).expect_error(403, "not_the_author").await;
}

#[tokio::test]
async fn an_author_off_the_list_changes_nothing_any_more() {
    let (server, editor, second) = with_authors(TestServer::with(&[]).await).await;
    let path = publish(&server, &editor, 1).await;
    let server = server.restarted(&[("NEWS_AUTHORS", &second.id)]);
    server.patch(&path).by(&editor).json(json!({ "title": "x" })).expect_error(403, "not_a_news_author").await;
    server.delete(&path).by(&editor).expect_error(403, "not_a_news_author").await;
}

every_database! {
    // A `text` column of MySQL holds 65,535 bytes, which is less than a body may be.
    async fn stores_the_longest_body(server: TestServer) {
        let (server, editor, _) = with_authors(server).await;
        let long = "é".repeat(100_000);
        let mut item = article(1);
        item["body"] = json!(long);
        let created = server.post("/api/v1/news").by(&editor).json(item).expect(201).await;
        assert_eq!(created["body"], long);
    }
}
