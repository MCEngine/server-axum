//! Tests of `audit`.

use serde_json::{Value, json};
use server_axum::db::{insert, sql};
use server_axum::modules::audit::{AuditEntry, AuditService, FleetAction, FleetEntry, SubjectType};
use server_axum::modules::auth::AuthService;
use server_axum::util::logger::LogLevel;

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

    async fn an_event_names_the_token_that_acted(server: TestServer) {
        let alice = server.register("alice").await;
        let body = json!({ "name": "ci", "scopes": ["product:write"] });
        let token = server.post("/api/v1/tokens").by(&alice).json(body).expect(201).await;
        let auth = server.service::<AuthService>();
        let machine = auth.authenticate(token["token"].as_str().unwrap()).await.unwrap().unwrap();
        let entry = AuditEntry {
            actor: Some(&machine),
            subject: (SubjectType::Product, "tools"),
            action: "product.created",
            metadata: None,
            ip: None,
        };
        server.service::<AuditService>().record(entry).await;
        let events = trail(&server, &alice, "/api/v1/me/audit?limit=1").await;
        assert_eq!((&events[0]["actor"], &events[0]["actor_token_id"]), (&json!("token"), &token["id"]));
        assert_eq!(events[0]["actor_account_id"], alice.id);
        assert!(events[0].get("metadata").is_none());
    }

    async fn the_trail_of_a_server_is_for_its_owner(server: TestServer) {
        let (alice, bob) = (server.register("alice").await, server.register("bob").await);
        let now = server.state.now();
        let owned = insert("minecraft_servers").set("id", "server").set("owner_account_id", alice.id.as_str());
        let owned = owned.set("server_key", "key").set("name", "survival").set("created_at", now).set("updated_at", now);
        server.state.db.execute(owned).await.unwrap();
        let failure = FleetEntry {
            server_id: "server",
            action: FleetAction::Failed,
            product_id: None,
            version_id: None,
            detail: Some(json!({ "error": "checksum mismatch" })),
            bytes_sent: Some(5),
        };
        server.service::<AuditService>().record_fleet(failure).await;
        let path = "/api/v1/fleet/servers/server/events";
        let mut page = server.get(path).by(&alice).expect(200).await;
        page["data"][0].as_object_mut().unwrap().remove("id").unwrap();
        let event = json!({
            "action": "failed", "created_at": START, "bytes_sent": 5,
            "detail": { "error": "checksum mismatch" },
        });
        assert_eq!(page, json!({ "data": [event], "next_cursor": null }));
        server.get(path).by(&bob).expect_error(404, "server_not_found").await;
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
