//! Tests of `identity`.

use futures_util::future::join_all;
use serde_json::{Value, json};
use server_axum::db::{sql, update};
use server_axum::modules::identity::{IdentityService, OrgRole};
use server_axum::util::clock::Timestamp;

use crate::support::database::every_database;
use crate::support::server::{PASSWORD, Person, START, TestServer};

async fn create_org(server: &TestServer, owner: &Person, handle: &str) -> Value {
    let org = json!({ "handle": handle, "displayName": "Acme" });
    server.post("/api/v1/orgs").by(owner).json(org).expect(201).await
}

async fn add_member(server: &TestServer, admin: &Person, handle: &str, role: &str) {
    let member = json!({ "handle": handle, "role": role });
    server.post("/api/v1/orgs/acme/members").by(admin).json(member).expect(204).await;
}

/// The handles and roles of the members of `acme`, sorted.
async fn members(server: &TestServer, member: &Person) -> Vec<(String, String)> {
    let list = server.get("/api/v1/orgs/acme/members").by(member).expect(200).await;
    let text = |value: &Value| value.as_str().unwrap().to_owned();
    let mut members: Vec<_> = list["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|member| (text(&member["user"]["handle"]), text(&member["role"])))
        .collect();
    members.sort();
    members
}

fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    expected.iter().map(|&(handle, role)| (handle.to_owned(), role.to_owned())).collect()
}

async fn sign_up(server: &TestServer, handle: &str, email: &str) -> Value {
    let body = json!({ "handle": handle, "displayName": "B", "email": email, "password": PASSWORD });
    server.post("/api/v1/auth/register").json(body).send().await.json()["error"]["code"].clone()
}

every_database! {
    async fn a_handle_goes_to_one_of_many_requests(server: TestServer) {
        let owner = server.register("owner").await;
        let create = |_| server.post("/api/v1/orgs").by(&owner).json(json!({ "handle": "acme", "displayName": "A" })).send();
        let mut answers: Vec<_> = join_all((0..6).map(create)).await.iter().map(|answer| answer.status).collect();
        answers.sort();
        assert_eq!(answers, [201, 409, 409, 409, 409, 409]);
    }

    async fn a_new_user_has_a_profile_and_one_unverified_primary_address(server: TestServer) {
        let alice = server.register("alice").await;
        let account = json!({
            "id": alice.id, "type": "user", "handle": "alice", "display_name": "alice", "created_at": START,
        });
        assert_eq!(server.get("/api/v1/accounts/alice").expect(200).await, account);
        assert_eq!(server.get("/api/v1/me").by(&alice).expect(200).await, account);
        let emails = server.get("/api/v1/me/emails").by(&alice).expect(200).await;
        assert_eq!(emails["data"].as_array().unwrap().len(), 1);
        assert_eq!(emails["data"][0]["email"], "alice@example.com");
        assert_eq!(emails["data"][0]["is_primary"], true);
        assert_eq!(emails["data"][0]["verified"], false);
    }

    async fn a_handle_and_an_address_belong_to_one_account(server: TestServer) {
        let alice = server.register("alice").await;
        create_org(&server, &alice, "acme").await;
        for (handle, email, code) in [
            ("alice", "b@example.com", "handle_taken"),
            // Users and organizations share one namespace.
            ("acme", "b@example.com", "handle_taken"),
            ("admin", "b@example.com", "handle_reserved"),
            ("api", "b@example.com", "handle_reserved"),
            ("bob", "alice@example.com", "email_taken"),
            ("bob", "ALICE@example.com", "email_taken"),
        ] {
            assert_eq!(sign_up(&server, handle, email).await, code, "{handle} {email}");
        }
        server.get("/api/v1/accounts/bob").expect_error(404, "account_not_found").await;
        let org = json!({ "handle": "alice", "displayName": "A" });
        server.post("/api/v1/orgs").by(&alice).json(org).expect_error(409, "handle_taken").await;
    }

    async fn a_handle_changes_once_in_thirty_days(server: TestServer) {
        let alice = server.register("alice").await;
        let rename = async |from: &str, to: &str| {
            let path = format!("/api/v1/accounts/{from}/handle");
            server.put(&path).by(&alice).json(json!({ "handle": to })).send().await
        };
        // The same handle again starts no cooldown.
        assert_eq!(rename("alice", "alice").await.status, 200);
        assert_eq!(rename("alice", "alicia").await.json()["handle"], "alicia");
        let old: Vec<Value> =
            server.state.db.fetch_all(sql("select account_id, handle from account_handle_history")).await.unwrap();
        assert_eq!(old, [json!({ "account_id": alice.id, "handle": "alice" })]);

        let start = Timestamp::parse(START).unwrap();
        server.clock.set(start.plus_days(29));
        let refused = rename("alicia", "alix").await;
        assert_eq!(refused.status, 409);
        assert_eq!(refused.json()["error"]["code"], "handle_cooldown");
        let details = json!({ "changed_at": START, "available_at": start.plus_days(30) });
        assert_eq!(refused.json()["error"]["details"], details);

        server.clock.set(start.plus_days(30).plus_seconds(-1));
        assert_eq!(rename("alicia", "alix").await.status, 409);
        // The session of the registration has ended by now.
        server.clock.set(start.plus_days(31));
        let identity = server.service::<IdentityService>();
        assert_eq!(identity.change_handle(&alice.id, "alix").await.unwrap().handle, "alix");
    }

    async fn a_profile_keeps_what_a_change_leaves_out(server: TestServer) {
        let alice = server.register("alice").await;
        let change = async |body: Value| server.patch("/api/v1/accounts/alice").by(&alice).json(body).expect(200).await;
        let changed = change(json!({ "bio": "Hello.", "displayName": "Alice" })).await;
        assert_eq!((&changed["bio"], &changed["display_name"]), (&json!("Hello."), &json!("Alice")));
        assert!(changed.get("avatar_url").is_none());
        let changed = change(json!({ "avatarUrl": "https://example.com/a.png" })).await;
        assert_eq!((&changed["bio"], &changed["avatar_url"]), (&json!("Hello."), &json!("https://example.com/a.png")));
        let changed = change(json!({ "bio": null })).await;
        assert!(changed.get("bio").is_none() && changed.get("avatar_url").is_some());

        for bad in [json!({ "handle": "x" }), json!({ "avatarUrl": "no" }), json!({ "avatarUrl": "javascript:alert(1)" }), json!({ "bio": "x".repeat(4097) })] {
            let request = server.patch("/api/v1/accounts/alice").by(&alice).json(bad);
            request.expect_error(400, "validation_failed").await;
        }
        let bob = server.register("bob").await;
        // Somebody else gets no 403, which would confirm what the account is.
        let request = server.patch("/api/v1/accounts/alice").by(&bob).json(json!({ "bio": "x" }));
        request.expect_error(404, "account_not_found").await;
    }

    async fn only_a_verified_address_becomes_the_primary_one(server: TestServer) {
        let (alice, bob) = (server.register("alice").await, server.register("bob").await);
        let add = json!({ "email": "second@example.com" });
        let second = server.post("/api/v1/me/emails").by(&alice).json(add.clone()).expect(201).await;
        assert_eq!((&second["is_primary"], &second["verified"]), (&json!(false), &json!(false)));
        server.post("/api/v1/me/emails").by(&bob).json(add).expect_error(409, "email_taken").await;
        // Whoever registers with an address that was only added gets it.
        let victim = json!({ "email": "victim@example.com" });
        server.post("/api/v1/me/emails").by(&alice).json(victim).expect(201).await;
        assert_eq!(sign_up(&server, "victim", "victim@example.com").await, Value::Null);

        let second = second["id"].as_str().unwrap();
        let primary = format!("/api/v1/me/emails/{second}/primary");
        server.post(&primary).by(&alice).expect_error(400, "email_not_verified").await;
        let verified = update("account_emails", sql("id = ?").bind(second)).set("verified_at", server.state.now());
        server.state.db.execute(verified).await.unwrap();
        // An address of somebody else does not exist.
        server.post(&primary).by(&bob).expect_error(404, "email_not_found").await;
        server.post(&primary).by(&alice).expect(204).await;

        let list = server.get("/api/v1/me/emails").by(&alice).expect(200).await;
        let list = list["data"].as_array().unwrap();
        let primaries: Vec<_> = list.iter().filter(|email| email["is_primary"] == true).collect();
        assert_eq!((list.len(), primaries.len()), (2, 1));
        assert_eq!(primaries[0]["email"], "second@example.com");

        let first = list.iter().find(|email| email["is_primary"] == false).unwrap()["id"].as_str().unwrap();
        let (first, second) = (format!("/api/v1/me/emails/{first}"), format!("/api/v1/me/emails/{second}"));
        server.delete(&second).by(&alice).expect_error(400, "email_is_primary").await;
        server.delete(&first).by(&bob).expect_error(404, "email_not_found").await;
        server.delete(&first).by(&alice).expect(204).await;
        server.delete(&first).by(&alice).expect_error(404, "email_not_found").await;
    }

    async fn a_new_organization_has_its_creator_as_owner(server: TestServer) {
        let (alice, bob) = (server.register("alice").await, server.register("bob").await);
        let org = create_org(&server, &alice, "acme").await;
        assert_eq!((&org["type"], &org["handle"], &org["display_name"]), (&json!("org"), &json!("acme"), &json!("Acme")));
        assert_eq!(server.get("/api/v1/accounts/acme").expect(200).await, org);
        assert_eq!(members(&server, &alice).await, pairs(&[("alice", "owner")]));

        let settings = server.get("/api/v1/orgs/acme/settings").by(&alice).expect(200).await;
        assert_eq!((&settings["membership_tier"], &settings["storage_used_bytes"]), (&json!("free"), &json!(0)));
        assert!(settings["storage_quota_bytes"].as_i64() > Some(0) && settings["max_file_bytes"].as_i64() > Some(0));
        for path in ["settings", "members"] {
            let path = format!("/api/v1/orgs/acme/{path}");
            server.get(&path).by(&bob).expect_error(404, "account_not_found").await;
        }
        let refused = server.service::<IdentityService>().create_org("sub", "Sub", org["id"].as_str().unwrap()).await;
        assert_eq!(refused.unwrap_err().code(), Some("invalid_owner"));
    }

    async fn members_come_change_and_go_and_the_owner_stays(server: TestServer) {
        let alice = server.register("alice").await;
        server.register("bob").await;
        let carol = server.register("carol").await;
        create_org(&server, &alice, "acme").await;
        create_org(&server, &alice, "other").await;
        let add = async |handle: &str, role: &str| {
            let member = json!({ "handle": handle, "role": role });
            server.post("/api/v1/orgs/acme/members").by(&alice).json(member).send().await.json()["error"]["code"].clone()
        };
        assert_eq!(add("bob", "owner").await, "cannot_invite_owner");
        assert_eq!(add("bob", "king").await, "validation_failed");
        assert_eq!(add("other", "member").await, "not_a_user");
        assert_eq!(add("nobody", "member").await, "account_not_found");
        assert_eq!(add("bob", "member").await, Value::Null);
        assert_eq!(add("bob", "member").await, "already_a_member");

        let change = async |handle: &str, role: &str| {
            let path = format!("/api/v1/orgs/acme/members/{handle}");
            server.patch(&path).by(&alice).json(json!({ "role": role })).send().await.json()["error"]["code"].clone()
        };
        assert_eq!(change("bob", "owner").await, "cannot_promote_to_owner");
        assert_eq!(change("alice", "member").await, "cannot_demote_owner");
        assert_eq!(change("carol", "member").await, "not_a_member");
        assert_eq!(change("bob", "admin").await, Value::Null);
        assert_eq!(members(&server, &alice).await, pairs(&[("alice", "owner"), ("bob", "admin")]));

        let remove = |handle: &str| server.delete(&format!("/api/v1/orgs/acme/members/{handle}")).by(&alice);
        remove("alice").expect_error(400, "cannot_remove_owner").await;
        add("carol", "member").await;
        server.delete("/api/v1/orgs/acme/members/bob").by(&carol).expect_error(403, "insufficient_role").await;
        server.delete("/api/v1/orgs/acme/members/carol").by(&carol).expect(204).await;
        remove("bob").expect(204).await;
        remove("bob").expect_error(404, "not_a_member").await;
        assert_eq!(members(&server, &alice).await, pairs(&[("alice", "owner")]));
    }

    async fn one_user_owns_five_organizations_at_most(server: TestServer) {
        let (alice, bob) = (server.register("alice").await, server.register("bob").await);
        let create = |n: usize| {
            let org = json!({ "handle": format!("org-{n}"), "displayName": "O" });
            server.post("/api/v1/orgs").by(&alice).json(org).send()
        };
        let answers = join_all((0..8).map(create)).await;
        assert_eq!(answers.iter().filter(|answer| answer.status == 201).count(), 5);
        assert!(answers.iter().any(|answer| answer.json()["error"]["code"] == "too_many_orgs"));

        create_org(&server, &bob, "acme").await;
        add_member(&server, &bob, "alice", "member").await;
        let give = server.post("/api/v1/orgs/acme/transfer").by(&bob).json(json!({ "handle": "alice" }));
        give.expect_error(409, "too_many_orgs").await;
    }

    async fn ownership_moves_to_a_member_and_never_doubles(server: TestServer) {
        let (alice, bob) = (server.register("alice").await, server.register("bob").await);
        server.register("carol").await;
        create_org(&server, &alice, "acme").await;
        add_member(&server, &alice, "bob", "admin").await;
        let transfer = |by: &Person, to: &str| {
            server.post("/api/v1/orgs/acme/transfer").by(by).json(json!({ "handle": to }))
        };
        transfer(&bob, "bob").expect_error(403, "insufficient_role").await;
        transfer(&alice, "carol").expect_error(400, "not_a_member").await;
        transfer(&alice, "alice").expect(204).await;
        transfer(&alice, "bob").expect(204).await;
        assert_eq!(members(&server, &bob).await, pairs(&[("alice", "admin"), ("bob", "owner")]));
        transfer(&alice, "alice").expect_error(403, "insufficient_role").await;
    }

    async fn two_transfers_at_once_leave_one_owner(server: TestServer) {
        let alice = server.register("alice").await;
        let mut heirs = Vec::new();
        let org = create_org(&server, &alice, "acme").await;
        for handle in ["bob", "carol"] {
            heirs.push(server.register(handle).await);
            add_member(&server, &alice, handle, "member").await;
        }
        let identity = server.service::<IdentityService>();
        let org = org["id"].as_str().unwrap();
        let give = |heir: &Person| {
            let (identity, heir) = (identity.clone(), heir.id.clone());
            let alice = &alice.id;
            async move { identity.transfer_ownership(org, alice, &heir).await }
        };
        let (one, other) = tokio::join!(give(&heirs[0]), give(&heirs[1]));
        assert_eq!([one.is_ok(), other.is_ok()].iter().filter(|&&ok| ok).count(), 1);
        let members = members(&server, &alice).await;
        assert_eq!(members.iter().filter(|(_, role)| role == "owner").count(), 1, "{members:?}");
    }

    async fn a_role_opens_what_is_at_or_below_it(server: TestServer) {
        let (alice, bob) = (server.register("alice").await, server.register("bob").await);
        let mallory = server.register("mallory").await;
        let org = create_org(&server, &alice, "acme").await;
        add_member(&server, &alice, "bob", "member").await;
        let identity = server.service::<IdentityService>();
        let org = org["id"].as_str().unwrap();
        assert_eq!(identity.require_role(org, &alice.id, OrgRole::Admin).await.unwrap(), OrgRole::Owner);
        let low = identity.require_role(org, &bob.id, OrgRole::Maintainer).await.unwrap_err();
        assert_eq!(low.code(), Some("insufficient_role"));
        let stranger = identity.require_role(org, &mallory.id, OrgRole::Member).await.unwrap_err();
        assert_eq!(stranger.code(), Some("account_not_found"));

        server.get("/api/v1/orgs/acme/members").by(&bob).expect(200).await;
        let invite = json!({ "handle": "mallory", "role": "member" });
        let request = server.post("/api/v1/orgs/acme/members").by(&bob).json(invite);
        request.expect_error(403, "insufficient_role").await;
    }

    async fn everybody_lists_the_organizations_they_are_in(server: TestServer) {
        let (alice, bob) = (server.register("alice").await, server.register("bob").await);
        let mine = async |person: &Person| server.get("/api/v1/me/orgs").by(person).expect(200).await;
        assert_eq!(mine(&alice).await, json!({ "data": [] }));
        let org = create_org(&server, &alice, "acme").await;
        assert_eq!(mine(&alice).await, json!({ "data": [{ "role": "owner", "joined_at": START, "org": org }] }));
        assert_eq!(mine(&bob).await, json!({ "data": [] }));
        add_member(&server, &alice, "bob", "maintainer").await;
        assert_eq!(mine(&bob).await, json!({ "data": [{ "role": "maintainer", "joined_at": START, "org": org }] }));
    }
}

#[tokio::test]
async fn an_account_has_five_addresses_at_most() {
    let server = TestServer::with(&[]).await;
    let alice = server.register("alice").await;
    let add = |n: usize| {
        let body = json!({ "email": format!("a{n}@example.com") });
        server.post("/api/v1/me/emails").by(&alice).json(body)
    };
    for n in 1..5 {
        add(n).expect(201).await;
    }
    add(5).expect_error(409, "too_many_emails").await;
}

#[tokio::test]
async fn a_malformed_handle_names_nobody_like_an_unused_one() {
    let server = TestServer::with(&[]).await;
    server.register("alice").await;
    let unused = server.get("/api/v1/accounts/nobody").expect(404).await;
    for handle in ["Not__Valid", "ALICE", "%00", "a%2Fb"] {
        assert_eq!(server.get(&format!("/api/v1/accounts/{handle}")).expect(404).await, unused, "{handle}");
    }
}

#[tokio::test]
async fn the_routes_of_an_account_need_a_person() {
    let server = TestServer::with(&[]).await;
    let alice = server.register("alice").await;
    let token = json!({ "name": "ci", "scopes": ["artifact:read"] });
    let token = server.post("/api/v1/tokens").by(&alice).json(token).expect(201).await;
    for path in ["/api/v1/me", "/api/v1/me/orgs", "/api/v1/me/emails"] {
        server.get(path).expect_error(401, "unauthorized").await;
        server.get(path).bearer(token["token"].as_str().unwrap()).expect_error(403, "session_required").await;
    }
}
