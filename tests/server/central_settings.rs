//! Tests of the MCLibs routes under `/api/mclibs`.

use serde_json::{Map, Value, json};

use crate::support::database::every_database;
use crate::support::server::TestServer;

const PATH: &str = "/api/mclibs/settings/MCPass";

#[tokio::test]
async fn refuses_a_setting_without_a_path() {
    let server = TestServer::with(&[]).await;
    let body = json!({ "setting": "", "value": "1" });
    server.put(PATH).with_master_key().json(body).expect_error(400, "validation_failed").await;
    let long = format!("/api/mclibs/settings/{}", "a".repeat(65));
    let body = json!({ "setting": "a", "value": "1" });
    server.put(&long).with_master_key().json(body).expect_error(400, "invalid_plugin").await;
}

every_database! {
    async fn keeps_the_settings_of_each_plugin(server: TestServer) {
        let put = async |path: &str, setting: &str, value: &str| {
            let body = json!({ "setting": setting, "value": value });
            server.put(path).with_master_key().json(body).expect(204).await;
        };
        // Each database sorts `_` in its own way, so the order does not count.
        let read = async || {
            let body = server.get(PATH).with_master_key().expect(200).await;
            let rows = body["settings"].as_array().expect("a list").iter();
            let rows = rows.map(|row| (row["setting"].as_str().expect("a path").to_owned(), row["value"].clone()));
            Value::Object(rows.collect::<Map<_, _>>())
        };
        assert_eq!(read().await, json!({}));

        put(PATH, "a.b", "1").await;
        put(PATH, "a.b", "\"é\"").await;
        put(PATH, "a.c.d", "2").await;
        put(PATH, "x_c.d", "3").await;
        put(PATH, "xyc.d", "5").await;
        put("/api/mclibs/settings/MCRealm", "a.b", "4").await;
        assert_eq!(read().await, json!({
            "a.b": "\"é\"", "a.c.d": "2", "x_c.d": "3",
            "xyc.d": "5",
        }));

        // A block takes the place of what was below it.
        put(PATH, "a", "{}").await;
        assert_eq!(read().await, json!({
            "a": "{}", "x_c.d": "3", "xyc.d": "5",
        }));
        for setting in ["a", "x_c"] {
            server.delete(PATH).with_master_key().json(json!({ "setting": setting })).expect(204).await;
        }
        assert_eq!(read().await, json!({ "xyc.d": "5" }));
        let other = server.get("/api/mclibs/settings/MCRealm").with_master_key().expect(200).await;
        assert_eq!(other, json!({ "settings": [{ "setting": "a.b", "value": "4" }] }));
    }
}
