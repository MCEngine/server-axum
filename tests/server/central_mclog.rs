//! Tests of the MCLog routes under `/api/mclog`.

use serde_json::{Value, json};

use crate::support::database::every_database;
use crate::support::server::{START, TestServer};

async fn add(server: &TestServer, contents: &str) -> Value {
    server.post("/api/mclog/logs").with_master_key().json(json!({ "contents": contents })).expect(201).await
}

every_database! {
    async fn stores_logs_and_finds_the_nearest_by_meaning(server: TestServer) {
        let diamonds = add(&server, "Steve mined diamonds").await;
        assert_eq!(diamonds, json!({ "id": 1, "contents": "Steve mined diamonds", "created_at": START }));
        add(&server, "Alex built a house").await;

        let embed = |id: i64, model: &str, embedding: Value| {
            let body = json!({ "model_name": model, "embedding": embedding });
            server.put(&format!("/api/mclog/logs/{id}/embeddings")).with_master_key().json(body)
        };
        embed(1, "openai/text-embedding-3-small", json!([0, 0, 1])).expect(204).await;
        embed(1, " Openai/Text-Embedding-3-Small", json!([1, 0, 0])).expect(204).await;
        embed(2, "openai/text-embedding-3-small", json!([0, 1, 0])).expect(204).await;
        embed(2, "another/model", json!([1, 0, 0])).expect(204).await;
        embed(99, "x/y", json!([1])).expect_error(404, "log_not_found").await;

        let search = |embedding: Value| {
            let body = json!({ "model_name": "openai/text-embedding-3-small", "embedding": embedding, "limit": 1 });
            server.post("/api/mclog/logs/search").with_master_key().json(body).expect(200)
        };
        let matches = search(json!([1, 0, 0])).await;
        assert_eq!(matches.to_string(), format!(
            r#"{{"matches":[{{"id":1,"contents":"Steve mined diamonds","created_at":"{START}","similarity":1}}]}}"#
        ));
        let similarity = search(json!([0.9, 0.1, 0])).await["matches"][0]["similarity"].as_f64().unwrap();
        assert!((similarity - 0.9 / 0.82_f64.sqrt()).abs() < 1e-12);

        let newest = server.get("/api/mclog/logs?limit=1").with_master_key().expect(200).await;
        assert_eq!(newest, json!({ "logs": [{ "id": 2, "contents": "Alex built a house", "created_at": START }] }));
        let count = server.get("/api/mclog/logs/count").with_master_key().expect(200).await;
        assert_eq!(count, json!({ "count": 2 }));
    }

    async fn prunes_the_entries_before_a_moment(server: TestServer) {
        add(&server, "old").await;
        let embedding = json!({ "model_name": "m", "embedding": [1] });
        server.put("/api/mclog/logs/1/embeddings").with_master_key().json(embedding).expect(204).await;
        server.clock.set(server.state.now().plus_days(1));
        let newer = add(&server, "new").await;
        let prune = |before: Value| {
            server.post("/api/mclog/logs/prune").with_master_key().json(json!({ "before": before }))
        };
        // The second entry was made at this moment, and not before it.
        let moment = json!(1_767_225_600_000_i64 + 86_400_000);
        assert_eq!(prune(moment.clone()).expect(200).await, json!({ "deleted": 1 }));
        assert_eq!(prune(moment).expect(200).await, json!({ "deleted": 0 }));
        prune(json!("yesterday")).expect_error(400, "validation_failed").await;
        let left = server.get("/api/mclog/logs").with_master_key().expect(200).await;
        assert_eq!(left, json!({ "logs": [newer] }));
    }

    async fn stores_the_longest_entry_and_embedding(server: TestServer) {
        // Both are longer than a MySQL `text`.
        add(&server, &"x".repeat(100_000)).await;
        let embedding = vec![0.123_456_789_012_345_67; 8192];
        let body = json!({ "model_name": "m", "embedding": embedding, "limit": 5 });
        server.put("/api/mclog/logs/1/embeddings").with_master_key().json(body.clone()).expect(204).await;
        let found = server.post("/api/mclog/logs/search").with_master_key().json(body).expect(200).await;
        assert!((found["matches"][0]["similarity"].as_f64().unwrap() - 1.0).abs() < 1e-9);
    }
}
