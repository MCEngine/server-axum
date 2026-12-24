//! Tests of `audit`.

use serde_json::{Value, json};
use server_axum::db::sql;
use server_axum::modules::audit::{AuditEntry, AuditService, SubjectType};
use server_axum::util::logger::LogLevel;

use crate::product::{token, upload};
use crate::support::database::every_database;
use crate::support::server::{Person, START, TestServer};

async fn create_org(server: &TestServer, owner: &Person) {
    let org = json!({ "handle": "acme", "displayName": "Acme" });
    server.post("/api/v1/orgs").by(owner).json(org).expect(201).await;
}

async fn trail(server: &TestServer, person: &Person, path: &str) -> Vec<Value> {
    let page = server.get(path).by(person).expect(200).await;
    page["data"].as_array().unwrap().clone()
}

fn actions(events: &[Value]) -> Vec<&str> {
    events.iter().map(|event| event["action"].as_str().unwrap()).collect()
}

every_database! {
    async fn an_organization_has_a_trail_for_its_admins(server: TestServer) {
        let (alice, mallory) = (server.register("alice").await, server.register("mallory").await);
        create_org(&server, &alice).await;
        let mut events = trail(&server, &alice, "/api/v1/orgs/acme/audit").await;
        let org = server.get("/api/v1/accounts/acme").expect(200).await["id"].clone();
        events[0].as_object_mut().unwrap().remove("id").unwrap();
        assert_eq!(events, [json!({
            "action": "org.created", "subject_type": "org", "subject_id": org, "created_at": START,
            "actor": "user", "actor_account_id": alice.id, "metadata": { "handle": "acme" },
        })]);

        server.get("/api/v1/orgs/acme/audit").by(&mallory).expect_error(404, "account_not_found").await;
        let member = json!({ "handle": "mallory", "role": "maintainer" });
        server.post("/api/v1/orgs/acme/members").by(&alice).json(member).expect(204).await;
        server.get("/api/v1/orgs/acme/audit").by(&mallory).expect_error(403, "insufficient_role").await;
    }

    async fn every_change_of_an_organization_is_in_its_trail(server: TestServer) {
        let alice = server.register("alice").await;
        server.register("bob").await;
        create_org(&server, &alice).await;
        let role = |role: &str| json!({ "handle": "bob", "role": role });
        server.post("/api/v1/orgs/acme/members").by(&alice).json(role("member")).expect(204).await;
        server.patch("/api/v1/orgs/acme/members/bob").by(&alice).json(role("admin")).expect(204).await;
        let token = json!({ "name": "ci", "scopes": ["artifact:write"] });
        let token = server.post("/api/v1/orgs/acme/tokens").by(&alice).json(token).expect(201).await["id"].clone();
        let path = format!("/api/v1/orgs/acme/tokens/{}", token.as_str().unwrap());
        server.delete(&path).by(&alice).expect(204).await;
        server.delete("/api/v1/orgs/acme/members/bob").by(&alice).expect(204).await;
        server.put("/api/v1/accounts/acme/handle").by(&alice).json(json!({ "handle": "apex" })).expect(200).await;

        let events = trail(&server, &alice, "/api/v1/orgs/apex/audit").await;
        assert_eq!(actions(&events), [
            "account.handle_changed", "org.member_removed", "token.revoked", "token.created",
            "org.member_role_changed", "org.member_added", "org.created",
        ]);
        let metadata: Vec<_> = events.iter().map(|event| &event["metadata"]).collect();
        assert_eq!(metadata, [
            &json!({ "from": "acme", "to": "apex" }), &json!({ "user": "bob" }), &json!({ "token": token }),
            &json!({ "token": token, "name": "ci", "scopes": ["artifact:write"] }),
            &json!({ "user": "bob", "role": "admin" }), &json!({ "user": "bob", "role": "member" }),
            &json!({ "handle": "acme" }),
        ]);
    }

    async fn everybody_pages_through_what_they_did_and_nothing_else(server: TestServer) {
        let (alice, bob) = (server.register("alice").await, server.register("bob").await);
        let mint = async |person: &Person| {
            let body = json!({ "name": "ci", "scopes": ["artifact:read"] });
            server.post("/api/v1/tokens").by(person).json(body).expect(201).await["id"].clone()
        };
        let mut mine = Vec::new();
        for _ in 0..3 {
            mine.insert(0, mint(&alice).await);
        }
        for _ in 0..3 {
            mint(&bob).await;
        }
        // The newest events of the server are those of Bob, which must not hide hers.
        let first = server.get("/api/v1/me/audit?limit=2").by(&alice).expect(200).await;
        let subjects = |page: &Value| -> Vec<Value> {
            page["data"].as_array().unwrap().iter().map(|event| event["subject_id"].clone()).collect()
        };
        assert_eq!(subjects(&first), mine[..2]);
        assert_eq!(first["next_cursor"], first["data"][1]["id"]);
        let next = format!("/api/v1/me/audit?limit=2&cursor={}", first["next_cursor"].as_str().unwrap());
        let second = server.get(&next).by(&alice).expect(200).await;
        assert_eq!((subjects(&second), &second["next_cursor"]), (mine[2..].to_vec(), &Value::Null));
        for bad in ["limit=0", "limit=101", "limit=x"] {
            let path = format!("/api/v1/me/audit?{bad}");
            server.get(&path).by(&alice).expect_error(400, "validation_failed").await;
        }
    }

    async fn the_whole_publishing_story_is_in_the_trail(server: TestServer) {
        let alice = server.register("alice").await;
        create_org(&server, &alice).await;
        let ci = server.post("/api/v1/tokens").by(&alice);
        let ci = ci.json(json!({ "name": "ci", "scopes": ["product:write", "artifact:write"] })).expect(201).await;
        let tools = json!({
            "slug": "acme-tools", "orgHandle": "acme", "name": "Tools", "summary": "Tools.", "kind": "bukkit_plugin",
        });
        let request = server.post("/api/v1/products").bearer(ci["token"].as_str().unwrap()).json(tools);
        let product = format!("/api/v1/products/{}", request.expect(201).await["id"].as_str().unwrap());
        upload(&server, &product, "1.0.0").by(&alice).expect(201).await;
        server.delete(&product).by(&alice).json(json!({ "slug": "acme-tools" })).expect(204).await;

        let events = trail(&server, &alice, "/api/v1/me/audit").await;
        assert_eq!(actions(&events), [
            "product.deleted", "product.version_published", "product.created", "token.created", "org.created",
        ]);
        // Knowing that a machine did this, and not a person, is often the point of looking.
        let created = &events[2];
        assert_eq!((&created["actor"], &created["actor_token_id"]), (&json!("token"), &ci["id"]));
        assert_eq!((&created["actor_account_id"], &events[1]["actor"]), (&json!(alice.id), &json!("user")));
    }

    async fn what_a_server_does_has_a_trail_of_its_own_for_its_owner(server: TestServer) {
        let (alice, bob) = (server.register("alice").await, server.register("bob").await);
        let token = token(&server, &alice, &["fleet:read", "fleet:write"]).await;
        let registered = server.post("/api/v1/fleet/servers").bearer(&token).json(json!({ "name": "survival" }));
        let path = format!("/api/v1/fleet/servers/{}", registered.expect(201).await["id"].as_str().unwrap());
        let plugins = json!({ "plugins": [{ "pluginId": "Essentials", "version": "2.19.0" }] });
        server.post(&format!("{path}/plugins")).bearer(&token).json(plugins).expect(204).await;
        let failure = json!({ "pluginId": "Essentials", "state": "failed", "error": "checksum mismatch" });
        server.post(&format!("{path}/events")).bearer(&token).json(failure).expect(204).await;

        let events = trail(&server, &alice, &format!("{path}/events")).await;
        assert_eq!(actions(&events), ["failed", "version_check"]);
        assert_eq!((&events[0]["detail"]["error"], &events[0]["created_at"]), (&json!("checksum mismatch"), &json!(START)));
        // Registering is something a person did, reporting something a server did.
        assert_eq!(actions(&trail(&server, &alice, "/api/v1/me/audit").await), ["server.registered"]);

        server.get(&format!("{path}/events")).by(&bob).expect_error(404, "server_not_found").await;
        server.get("/api/v1/fleet/servers/other/events").by(&alice).expect_error(404, "server_not_found").await;
    }
}

#[tokio::test]
async fn a_log_that_fails_is_reported_and_stops_nothing() {
    let server = TestServer::with(&[]).await;
    let alice = server.register("alice").await;
    server.state.db.execute(sql("drop table audit_events")).await.unwrap();
    let entry = AuditEntry { actor: None, subject: (SubjectType::Org, "x"), action: "test", metadata: None, ip: None };
    server.service::<AuditService>().record(entry).await;
    let warned =
        |server: &TestServer| server.state.logger.lines().iter().filter(|line| line.level != LogLevel::Info).count();
    assert_eq!(warned(&server), 1);
    create_org(&server, &alice).await;
    assert_eq!(warned(&server), 2);
}
