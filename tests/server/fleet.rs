//! Tests of `fleet`.

use serde::Deserialize;
use serde_json::{Value, json};
use server_axum::db::sql;

use crate::product::{acme_tools, token, upload};
use crate::support::database::every_database;
use crate::support::server::{Person, TestRequest, TestServer};

/// Somebody with a server, the token that server holds, and a plugin with two versions.
struct Fleet {
    server: TestServer,
    operator: Person,
    token: String,
    /// The path of the Minecraft server.
    path: String,
    /// The path of the product.
    product: String,
}

impl Fleet {
    async fn on(server: TestServer) -> Self {
        let operator = server.register("operator").await;
        let token = token(&server, &operator, &["fleet:read", "fleet:write", "artifact:read"]).await;
        let registered = server.post("/api/v1/fleet/servers").bearer(&token).json(json!({ "name": "survival" }));
        let path = format!("/api/v1/fleet/servers/{}", registered.expect(201).await["id"].as_str().unwrap());
        let product = acme_tools(&server, &operator).await;
        for version in ["2.19.0", "2.20.1"] {
            upload(&server, &product, version).by(&operator).expect(201).await;
        }
        Self { server, operator, token, path, product }
    }

    fn reporting(&self, plugins: Value) -> TestRequest<'_> {
        let facts = json!({ "platform": "paper", "mcVersion": "26.4", "agentVersion": "0.0.0", "plugins": plugins });
        self.server.post(&format!("{}/plugins", self.path)).bearer(&self.token).json(facts)
    }

    async fn report(&self, plugins: Value) {
        self.reporting(plugins).expect(204).await;
    }

    fn wanting(&self, version: Value, product: Value) -> TestRequest<'_> {
        let request = self.server.put(&format!("{}/plugins/AcmeTools", self.path)).by(&self.operator);
        request.json(json!({ "version": version, "product": product }))
    }

    async fn want(&self, version: &str) {
        self.wanting(json!(version), json!("acme-tools")).expect(204).await;
    }

    async fn mark_for_deletion(&self, plugin: &str) {
        self.server.delete(&format!("{}/plugins/{plugin}", self.path)).by(&self.operator).expect(204).await;
    }

    async fn outcome(&self, outcome: Value) {
        self.server.post(&format!("{}/events", self.path)).bearer(&self.token).json(outcome).expect(204).await;
    }

    async fn read(&self) -> Value {
        self.server.get(&self.path).by(&self.operator).expect(200).await
    }

    async fn actions(&self) -> Value {
        let desired = self.server.get(&format!("{}/desired", self.path)).bearer(&self.token).expect(200).await;
        assert_eq!(desired["poll_after_seconds"], 300);
        desired["actions"].clone()
    }
}

fn tools(version: &str) -> Value {
    json!({ "pluginId": "AcmeTools", "version": version })
}

every_database! {
    async fn shows_the_key_of_a_server_once(server: TestServer) {
        let operator = server.register("operator").await;
        let new = json!({ "name": " survival ", "serverUrl": "https://play.example.com" });
        let created = server.post("/api/v1/fleet/servers").by(&operator).json(new).expect(201).await;
        let names: Vec<_> = created.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(names, ["id", "name", "created_at", "server_url", "server_key"]);
        assert_eq!(created["name"], "survival");

        let path = format!("/api/v1/fleet/servers/{}", created["id"].as_str().unwrap());
        let read = server.get(&path).by(&operator).expect(200).await;
        assert_eq!((read.get("server_key"), &read["plugins"]), (None, &json!([])));
        let listed = server.get("/api/v1/fleet/servers").by(&operator).expect(200).await;
        assert_eq!(listed["data"].as_array().unwrap().len(), 1);
        assert!(!listed.to_string().contains(created["server_key"].as_str().unwrap()));
    }

    async fn hides_the_server_of_somebody_else_like_a_missing_one(server: TestServer) {
        let fleet = Fleet::on(server).await;
        let stranger = fleet.server.register("stranger").await;
        let theirs = fleet.server.get(&fleet.path).by(&stranger).expect(404).await;
        let missing = fleet.server.get("/api/v1/fleet/servers/01ABCDEFGHJKMNPQRSTVWXYZ00").by(&stranger);
        assert_eq!(theirs, missing.expect(404).await);
        fleet.server.delete(&fleet.path).by(&stranger).expect_error(404, "server_not_found").await;
    }

    async fn an_address_is_used_once_by_each_operator(server: TestServer) {
        let (one, two) = (server.register("one").await, server.register("two").await);
        let play = json!({ "name": "survival", "serverUrl": "https://play.example.com" });
        let created = server.post("/api/v1/fleet/servers").by(&one).json(play.clone()).expect(201).await;
        server.post("/api/v1/fleet/servers").by(&two).json(play.clone()).expect(201).await;
        let again = server.post("/api/v1/fleet/servers").by(&one).json(play.clone());
        again.expect_error(409, "server_url_taken").await;

        let other = server.post("/api/v1/fleet/servers").by(&one).json(json!({ "name": "creative" }));
        let other = format!("/api/v1/fleet/servers/{}", other.expect(201).await["id"].as_str().unwrap());
        server.patch(&other).by(&one).json(play.clone()).expect_error(409, "server_url_taken").await;
        // Its own address again is no clash, and null takes it away.
        let path = format!("/api/v1/fleet/servers/{}", created["id"].as_str().unwrap());
        server.patch(&path).by(&one).json(play).expect(200).await;
        let cleared = server.patch(&path).by(&one).json(json!({ "serverUrl": null })).expect(200).await;
        assert_eq!((cleared.get("server_url"), &cleared["name"]), (None, &json!("survival")));
    }

    async fn a_report_replaces_what_a_server_has(server: TestServer) {
        let fleet = Fleet::on(server).await;
        fleet.report(json!([tools("2.19.0"), { "pluginId": "Vault", "version": null }])).await;
        fleet.report(json!([tools("2.19.0")])).await;
        let read = fleet.read().await;
        assert_eq!((&read["platform"], &read["mc_version"]), (&json!("paper"), &json!("26.4")));
        assert_eq!(read["last_seen_at"], "2026-01-01T00:00:00.000Z");
        let expected = json!([{
            "plugin_id": "AcmeTools",
            "state": "installed",
            "installed_version": "2.19.0",
            "desired_version": null,
            "drifted": false,
        }]);
        assert_eq!(read["plugins"].to_string(), expected.to_string());
        assert_eq!(fleet.actions().await, json!([]));

        // A plugin named twice is there once, and a product has to exist.
        fleet.report(json!([tools("2.19.0"), tools("2.20.1")])).await;
        assert_eq!(fleet.read().await["plugins"][0]["installed_version"], "2.20.1");
        let unknown = json!([{ "pluginId": "AcmeTools", "version": "1", "productId": "nope" }]);
        fleet.reporting(unknown).expect_error(404, "product_not_found").await;
        let product_id = fleet.product.rsplit('/').next().unwrap();
        fleet.report(json!([{ "pluginId": "AcmeTools", "version": "1", "productId": product_id }])).await;
        assert_eq!(fleet.read().await["plugins"][0]["product_id"], product_id);
    }

    async fn a_wanted_version_outlives_a_report_until_it_is_there(server: TestServer) {
        let fleet = Fleet::on(server).await;
        fleet.report(json!([tools("2.19.0")])).await;
        fleet.want("2.20.1").await;
        fleet.report(json!([tools("2.19.0")])).await;
        let plugin = fleet.read().await["plugins"][0].clone();
        let states = |plugin: &Value| (plugin["state"].clone(), plugin["drifted"].clone());
        assert_eq!(plugin["desired_version"], "2.20.1");
        assert_eq!(states(&plugin), (json!("pending_update"), json!(true)));

        let action = fleet.actions().await[0].clone();
        let file = fleet.server.get(&format!("{}/versions/2.20.1", fleet.product)).expect(200).await["file"].clone();
        let expected = json!({
            "action": "update",
            "plugin_id": "AcmeTools",
            "product_id": fleet.product.rsplit('/').next().unwrap(),
            "from_version": "2.19.0",
            "to_version": "2.20.1",
            "download_url": format!("{}/versions/2.20.1/download", fleet.product),
            "sha256": file["sha256"],
            "size_bytes": file["size_bytes"],
        });
        assert_eq!(action.to_string(), expected.to_string());

        fleet.report(json!([tools("2.20.1")])).await;
        assert_eq!(states(&fleet.read().await["plugins"][0]), (json!("installed"), json!(false)));
        assert_eq!(fleet.actions().await, json!([]));
    }

    async fn installs_what_a_server_does_not_have(server: TestServer) {
        let fleet = Fleet::on(server).await;
        fleet.report(json!([])).await;
        fleet.want("2.20.1").await;
        let action = &fleet.actions().await[0];
        assert_eq!((&action["action"], &action["from_version"]), (&json!("install"), &Value::Null));
    }

    async fn a_wanted_install_outlives_a_report_that_does_not_name_it(server: TestServer) {
        let fleet = Fleet::on(server).await;
        fleet.want("2.20.1").await;
        fleet.report(json!([{ "pluginId": "Vault", "version": "1" }])).await;
        assert_eq!(fleet.actions().await[0]["action"], "install");
        fleet.report(json!([tools("2.20.1")])).await;
        assert_eq!(fleet.read().await["plugins"].as_array().unwrap().len(), 1);
        assert_eq!(fleet.actions().await, json!([]));
        // What was there and is not reported any more is gone, wanted or not.
        fleet.want("2.19.0").await;
        fleet.report(json!([])).await;
        assert_eq!(fleet.read().await["plugins"], json!([]));
    }

    async fn never_turns_a_server_back(server: TestServer) {
        let fleet = Fleet::on(server).await;
        fleet.report(json!([tools("2.19.0")])).await;
        fleet.want("2.19.0").await;
        // Somebody updated it by hand.
        fleet.report(json!([tools("2.20.1")])).await;
        assert_eq!(fleet.read().await["plugins"][0]["state"], "pending_update");
        assert_eq!(fleet.actions().await, json!([]));
    }

    async fn a_deletion_is_wanted_until_the_plugin_is_gone(server: TestServer) {
        let fleet = Fleet::on(server).await;
        fleet.report(json!([{ "pluginId": "Vault", "version": "1.7.3" }])).await;
        fleet.mark_for_deletion("Vault").await;
        // The file is still there until the server restarts.
        fleet.report(json!([{ "pluginId": "Vault", "version": "1.7.3" }])).await;
        assert_eq!(fleet.actions().await, json!([{ "action": "delete", "plugin_id": "Vault" }]));

        fleet.outcome(json!({ "pluginId": "Vault", "state": "installed" })).await;
        assert_eq!(fleet.read().await["plugins"], json!([]));
        let again = fleet.server.delete(&format!("{}/plugins/Vault", fleet.path)).by(&fleet.operator);
        again.expect_error(404, "plugin_not_found").await;
    }

    async fn skips_what_can_no_longer_be_downloaded(server: TestServer) {
        let fleet = Fleet::on(server).await;
        fleet.report(json!([tools("2.19.0")])).await;
        fleet.want("2.20.1").await;
        fleet.server.delete(&format!("{}/versions/2.20.1", fleet.product)).by(&fleet.operator).expect(204).await;
        assert_eq!(fleet.actions().await, json!([]));
    }

    async fn records_a_failure_with_its_reason(server: TestServer) {
        let fleet = Fleet::on(server).await;
        fleet.report(json!([tools("2.19.0")])).await;
        fleet.outcome(json!({ "pluginId": "AcmeTools", "state": "failed", "error": "checksum mismatch" })).await;
        let plugin = &fleet.read().await["plugins"][0];
        assert_eq!((&plugin["state"], &plugin["last_error"]), (&json!("failed"), &json!("checksum mismatch")));

        #[derive(Deserialize)]
        struct Event {
            action: String,
        }
        let events = sql("select action from fleet_events order by action");
        let events: Vec<Event> = fleet.server.state.db.fetch_all(events).await.unwrap();
        assert_eq!(events.iter().map(|event| event.action.as_str()).collect::<Vec<_>>(), ["failed", "version_check"]);
    }

    async fn a_server_goes_with_everything_of_it(server: TestServer) {
        let fleet = Fleet::on(server).await;
        fleet.report(json!([tools("2.19.0")])).await;
        fleet.server.delete(&fleet.path).by(&fleet.operator).expect(204).await;
        fleet.server.get(&fleet.path).by(&fleet.operator).expect_error(404, "server_not_found").await;
        for table in ["server_plugins", "fleet_events", "minecraft_servers"] {
            let rows: Vec<Value> = fleet.server.state.db.fetch_all(sql(format!("select * from {table}"))).await.unwrap();
            assert!(rows.is_empty(), "{table}");
        }
    }

    async fn a_report_and_a_wish_at_once_keep_the_wish(server: TestServer) {
        let fleet = Fleet::on(server).await;
        fleet.report(json!([tools("2.19.0")])).await;
        for _ in 0..5 {
            fleet.wanting(Value::Null, Value::Null).expect(204).await;
            tokio::join!(fleet.report(json!([tools("2.19.0")])), fleet.want("2.20.1"));
            assert_eq!(fleet.read().await["plugins"][0]["desired_version"], "2.20.1");
        }
        tokio::join!(fleet.report(json!([tools("2.19.0")])), fleet.mark_for_deletion("AcmeTools"));
        assert_eq!(fleet.actions().await[0]["action"], "delete");
    }
}

#[tokio::test]
async fn refuses_a_wish_that_cannot_come_true() {
    let fleet = Fleet::on(TestServer::with(&[]).await).await;
    fleet.wanting(json!("9.9.9"), json!("acme-tools")).expect_error(404, "version_not_found").await;
    fleet.wanting(json!("2.20.1"), json!("nope")).expect_error(404, "product_not_found").await;
    fleet.wanting(json!("2.20.1"), Value::Null).expect_error(400, "product_required").await;
}

#[tokio::test]
async fn tells_nothing_of_a_private_product_of_others() {
    let fleet = Fleet::on(TestServer::with(&[]).await).await;
    let server = &fleet.server;
    let stranger = server.register("stranger").await;
    let theirs = server.post("/api/v1/fleet/servers").by(&stranger).json(json!({ "name": "theirs" })).expect(201).await;
    let path = format!("/api/v1/fleet/servers/{}", theirs["id"].as_str().unwrap());
    let want = || {
        let wish = json!({ "version": "2.20.1", "product": "acme-tools" });
        server.put(&format!("{path}/plugins/AcmeTools")).by(&stranger).json(wish)
    };
    want().expect(204).await;
    server.patch(&fleet.product).by(&fleet.operator).json(json!({ "visibility": "private" })).expect(200).await;
    want().expect_error(404, "product_not_found").await;
    let desired = server.get(&format!("{path}/desired")).by(&stranger).expect(200).await;
    assert_eq!(desired["actions"], json!([]));
    // Its own organization goes on.
    fleet.want("2.20.1").await;
    assert_eq!(fleet.actions().await[0]["action"], "install");
}

#[tokio::test]
async fn asks_each_token_for_its_scope() {
    let fleet = Fleet::on(TestServer::with(&[]).await).await;
    let reader = token(&fleet.server, &fleet.operator, &["artifact:read"]).await;
    let desired = fleet.server.get(&format!("{}/desired", fleet.path)).bearer(&reader);
    desired.expect_error(403, "missing_scope").await;
    let register = fleet.server.post("/api/v1/fleet/servers").bearer(&reader).json(json!({ "name": "x" }));
    register.expect_error(403, "missing_scope").await;
    fleet.server.get(&fleet.path).bearer(&fleet.token).expect_error(403, "session_required").await;
}

#[tokio::test]
async fn names_every_field_of_a_report_that_is_wrong() {
    let fleet = Fleet::on(TestServer::with(&[]).await).await;
    let plugins = json!([{ "pluginId": " ", "sha256": "X" }, 1]);
    let error = fleet.reporting(plugins).expect_error(400, "validation_failed").await;
    let issues = json!([
        { "path": "plugins.0.pluginId", "message": "String must contain at least 1 character(s)" },
        { "path": "plugins.0.version", "message": "Required" },
        { "path": "plugins.0.sha256", "message": "Invalid" },
        { "path": "plugins.1", "message": "Expected object, received number" },
    ]);
    assert_eq!(error["details"]["issues"], issues);
}
