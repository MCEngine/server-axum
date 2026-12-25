//! Tests of `auth`.

use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::{Value, json};
use server_axum::db::sql;
use server_axum::modules::auth::{AuthService, Credential, Device, NewApiToken, Scope};
use server_axum::util::clock::Timestamp;

use crate::product::{acme_tools, upload};
use crate::support::database::every_database;
use crate::support::server::{Answer, PASSWORD, Person, START, TestServer};

fn registration(handle: &str) -> Value {
    let email = format!("{handle}@example.com");
    json!({ "handle": handle, "displayName": handle, "email": email, "password": PASSWORD })
}

/// The refresh cookie an answer sets, as a browser sends it back.
fn cookie_of(answer: &Answer) -> String {
    answer.header("set-cookie").unwrap().split(';').next().unwrap().to_owned()
}

async fn sign_in(server: &TestServer, handle: &str, device: &str) -> Value {
    let body = json!({ "email": format!("{handle}@example.com"), "password": PASSWORD, "deviceLabel": device });
    server.post("/api/v1/auth/login").json(body).expect(200).await
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}

async fn mint(server: &TestServer, person: &Person, path: &str, name: &str, scopes: &[&str]) -> Value {
    server.post(path).by(person).json(json!({ "name": name, "scopes": scopes })).expect(201).await
}

/// `alice` owns the organization `acme`.
async fn with_org(server: &TestServer) -> Person {
    let alice = server.register("alice").await;
    let org = json!({ "handle": "acme", "displayName": "Acme" });
    server.post("/api/v1/orgs").by(&alice).json(org).expect(201).await;
    alice
}

async fn member(server: &TestServer, owner: &Person, handle: &str, role: &str) -> Person {
    let person = server.register(handle).await;
    let body = json!({ "handle": handle, "role": role });
    server.post("/api/v1/orgs/acme/members").by(owner).json(body).expect(204).await;
    person
}

const ORG_TOKENS: &str = "/api/v1/orgs/acme/tokens";

every_database! {
    async fn a_stolen_refresh_token_ends_its_session_and_no_other(server: TestServer) {
        let alice = server.register("alice").await;
        let auth = server.service::<AuthService>();
        assert!(auth.authenticate(&alice.access_token).await.unwrap().is_some());

        let next = auth.refresh(&alice.refresh_token).await.unwrap();
        assert_eq!(auth.refresh(&alice.refresh_token).await.unwrap_err().code(), Some("invalid_refresh_token"));
        let other = auth.login("alice@example.com", PASSWORD, Device::default()).await.unwrap();
        auth.logout(&next.session_id).await.unwrap();
        assert!(auth.authenticate(&next.access_token).await.unwrap().is_none());

        assert_eq!(auth.refresh(&next.refresh_token).await.unwrap_err().code(), Some("invalid_refresh_token"));
        assert!(auth.authenticate(&other.access_token).await.unwrap().is_some());

        let third = auth.login("alice@example.com", PASSWORD, Device::default()).await.unwrap();
        let taken = auth.refresh(&third.refresh_token).await.unwrap();
        server.clock.set(server.state.now().plus_seconds(31));
        assert_eq!(auth.refresh(&third.refresh_token).await.unwrap_err().code(), Some("refresh_token_reused"));
        assert!(auth.authenticate(&taken.access_token).await.unwrap().is_none());
        assert!(auth.authenticate(&other.access_token).await.unwrap().is_some());
    }

    async fn an_api_token_works_until_it_expires_or_is_revoked(server: TestServer) {
        let alice = server.register("alice").await;
        let auth = server.service::<AuthService>();
        let mint = async |scopes: &[&str], days| {
            let scopes: Vec<_> = scopes.iter().map(|&scope| scope.to_owned()).collect();
            let (owner_account_id, created_by) = (alice.id.as_str(), alice.id.as_str());
            let new = NewApiToken { owner_account_id, created_by, name: "ci", scopes: &scopes, expires_in_days: days };
            auth.create_api_token(new).await
        };
        assert_eq!(mint(&["nope"], None).await.unwrap_err().code(), Some("unknown_scope"));
        assert_eq!(mint(&[], None).await.unwrap_err().code(), Some("no_scopes"));

        let (forever, stored) = mint(&["artifact:read", "artifact:read"], None).await.unwrap();
        let (one_day, _) = mint(&["artifact:read"], Some(1)).await.unwrap();
        let actor = auth.authenticate(&forever).await.unwrap().unwrap();
        assert!(matches!(&actor.credential, Credential::Token { scopes, .. } if scopes.len() == 1));
        assert!(auth.authenticate(&one_day).await.unwrap().is_some());
        assert!(auth.authenticate(&format!("{forever}x")).await.unwrap().is_none());

        server.clock.set(server.state.now().plus_days(1));
        assert!(auth.authenticate(&one_day).await.unwrap().is_none());
        auth.revoke_api_token(&alice.id, &stored.id).await.unwrap();
        assert!(auth.authenticate(&forever).await.unwrap().is_none());
    }

    async fn registering_answers_a_token_and_hides_the_refresh_token_from_scripts(server: TestServer) {
        let answer = server.post("/api/v1/auth/register").json(registration("alice")).send().await;
        assert_eq!(answer.status, 201);
        let body = answer.json();
        assert_eq!((&body["token_type"], &body["expires_in"]), (&json!("Bearer"), &json!(900)));
        assert_eq!(body.as_object().unwrap().len(), 3);
        let cookie = answer.header("set-cookie").unwrap();
        assert!(cookie.starts_with("mcpm_refresh="));
        assert!(cookie.ends_with("; Max-Age=2592000; Path=/api/v1/auth; HttpOnly; SameSite=Lax"), "{cookie}");
        server.get("/api/v1/me").bearer(text(&body["access_token"])).expect(200).await;
        sign_in(&server, "alice", "laptop").await;
    }

    async fn a_refresh_cookie_works_once(server: TestServer) {
        let registered = server.post("/api/v1/auth/register").json(registration("alice")).send().await;
        let cookie = cookie_of(&registered);
        server.post("/api/v1/auth/refresh").expect_error(401, "no_refresh_token").await;
        let refreshed =
            server.post("/api/v1/auth/refresh").header("cookie", &format!("theme=dark; {cookie}")).send().await;
        assert_eq!(refreshed.status, 200);
        let next = cookie_of(&refreshed);
        assert_ne!(next, cookie);
        let replay = server.post("/api/v1/auth/refresh").header("cookie", &cookie);
        replay.expect_error(401, "invalid_refresh_token").await;

        server.clock.set(Timestamp::parse(START).unwrap().plus_days(31));
        let late = server.post("/api/v1/auth/refresh").header("cookie", &next);
        late.expect_error(401, "session_expired").await;
    }

    async fn a_refresh_token_used_twice_at_once_works_once(server: TestServer) {
        let alice = server.register("alice").await;
        let auth = server.service::<AuthService>();
        let (one, other) = tokio::join!(auth.refresh(&alice.refresh_token), auth.refresh(&alice.refresh_token));
        assert_eq!([one.is_ok(), other.is_ok()].iter().filter(|&&ok| ok).count(), 1);
    }

    async fn signing_out_ends_this_session_and_no_other(server: TestServer) {
        let registered = server.post("/api/v1/auth/register").json(registration("alice")).send().await;
        let access = registered.json()["access_token"].clone();
        let other = sign_in(&server, "alice", "phone").await;
        let left = server.post("/api/v1/auth/logout").bearer(text(&access)).send().await;
        assert_eq!(left.status, 204);
        let cleared = "mcpm_refresh=; Path=/api/v1/auth; Expires=Thu, 01 Jan 1970 00:00:00 GMT";
        assert_eq!(left.header("set-cookie"), Some(cleared));
        // The token has not expired. The session is what makes signing out mean something.
        server.get("/api/v1/me").bearer(text(&access)).expect_error(401, "unauthorized").await;
        server.get("/api/v1/me").bearer(text(&other["access_token"])).expect(200).await;

        let replay = server.post("/api/v1/auth/refresh").header("cookie", &cookie_of(&registered));
        replay.expect_error(401, "invalid_refresh_token").await;
        server.get("/api/v1/me").bearer(text(&other["access_token"])).expect(200).await;
    }

    async fn signing_out_needs_only_the_cookie(server: TestServer) {
        let registered = server.post("/api/v1/auth/register").json(registration("alice")).send().await;
        let cookie = cookie_of(&registered);
        let left = server.post("/api/v1/auth/logout").header("cookie", &cookie).send().await;
        assert!(left.status == 204 && left.header("set-cookie").unwrap().starts_with("mcpm_refresh=;"));
        server.post("/api/v1/auth/refresh").header("cookie", &cookie).expect(401).await;
        server.post("/api/v1/auth/logout").expect(204).await;
    }

    async fn a_new_password_signs_the_other_devices_out(server: TestServer) {
        let alice = server.register("alice").await;
        let phone = sign_in(&server, "alice", "phone").await;
        let change = |current: &str, next: &str| {
            let body = json!({ "currentPassword": current, "newPassword": next });
            server.put("/api/v1/me/password").by(&alice).json(body)
        };
        change("not the password", "another long passphrase").expect_error(403, "wrong_password").await;
        change(PASSWORD, "short").expect_error(400, "validation_failed").await;
        change(PASSWORD, "another long passphrase").expect(204).await;
        server.get("/api/v1/me").by(&alice).expect(200).await;
        server.get("/api/v1/me").bearer(text(&phone["access_token"])).expect(401).await;
        let login = |password: &str| {
            let body = json!({ "email": "alice@example.com", "password": password });
            server.post("/api/v1/auth/login").json(body)
        };
        login(PASSWORD).expect_error(401, "invalid_credentials").await;
        login("another long passphrase").expect(200).await;
    }

    async fn every_device_has_its_own_session(server: TestServer) {
        let alice = server.register("alice").await;
        let (laptop, phone) = (sign_in(&server, "alice", "laptop").await, sign_in(&server, "alice", "phone").await);
        let laptop = text(&laptop["access_token"]);
        let list = server.get("/api/v1/me/sessions").bearer(laptop).expect(200).await;
        let sessions = list["data"].as_array().unwrap();
        assert_eq!(sessions.len(), 3);
        let current: Vec<_> = sessions.iter().filter(|session| session["current"] == true).collect();
        assert_eq!((current.len(), &current[0]["device_label"]), (1, &json!("laptop")));
        let of_phone = sessions.iter().find(|session| session["device_label"] == "phone").unwrap();
        let path = format!("/api/v1/me/sessions/{}", text(&of_phone["id"]));

        let bob = server.register("bob").await;
        server.delete(&path).by(&bob).expect_error(404, "session_not_found").await;
        server.delete(&path).bearer(laptop).expect(204).await;
        server.get("/api/v1/me").bearer(laptop).expect(200).await;
        server.get("/api/v1/me").bearer(text(&phone["access_token"])).expect(401).await;
        server.get("/api/v1/me").by(&alice).expect(200).await;
    }

    async fn a_token_is_shown_once_and_stored_as_a_hash(server: TestServer) {
        let alice = server.register("alice").await;
        let created = mint(&server, &alice, "/api/v1/tokens", " ci ", &["artifact:write"]).await;
        assert!(text(&created["token"]).starts_with("mcpm_"));
        assert_eq!(text(&created["prefix"]).len(), 8);
        let creator = json!({ "id": alice.id, "handle": "alice", "display_name": "alice" });
        assert_eq!((&created["name"], &created["created_by"]), (&json!("ci"), &creator));

        let mut listed = created.clone();
        listed.as_object_mut().unwrap().remove("token");
        assert_eq!(server.get("/api/v1/tokens").by(&alice).expect(200).await, json!({ "data": [listed] }));
        let stored: Value = server.state.db.fetch_one(sql("select token_hash from api_tokens")).await.unwrap();
        let hash = text(&stored["token_hash"]);
        assert!(hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()));
    }

    async fn a_token_cannot_be_a_person_or_be_revoked_by_another(server: TestServer) {
        let (alice, bob) = (server.register("alice").await, server.register("bob").await);
        let created = mint(&server, &alice, "/api/v1/tokens", "ci", &["artifact:write"]).await;
        // Otherwise a leaked token could mint itself a wider one.
        let wider = json!({ "name": "wider", "scopes": ["product:write"] });
        let request = server.post("/api/v1/tokens").bearer(text(&created["token"])).json(wider);
        request.expect_error(403, "session_required").await;

        let path = format!("/api/v1/tokens/{}", text(&created["id"]));
        server.delete(&path).by(&bob).expect_error(404, "token_not_found").await;
        let auth = server.service::<AuthService>();
        assert!(auth.authenticate(text(&created["token"])).await.unwrap().is_some());
        server.delete(&path).by(&alice).expect(204).await;
        assert!(auth.authenticate(text(&created["token"])).await.unwrap().is_none());
    }

    async fn a_token_belongs_to_an_account_its_maker_administers(server: TestServer) {
        let alice = with_org(&server).await;
        let bob = member(&server, &alice, "bob", "maintainer").await;
        let mallory = server.register("mallory").await;
        let org = server.get("/api/v1/accounts/acme").expect(200).await["id"].clone();
        let mint_for = |by: &Person, owner: &Value| {
            let body = json!({ "name": "ci", "scopes": ["artifact:write"], "ownerAccountId": owner });
            server.post("/api/v1/tokens").by(by).json(body)
        };
        // The id of an account is public, so it proves nothing.
        mint_for(&mallory, &json!(alice.id)).expect_error(404, "account_not_found").await;
        mint_for(&mallory, &org).expect_error(404, "account_not_found").await;
        mint_for(&mallory, &json!("nobody")).expect_error(404, "account_not_found").await;
        mint_for(&bob, &org).expect_error(403, "insufficient_role").await;
        mint_for(&alice, &org).expect(201).await;
        assert_eq!(server.get("/api/v1/tokens").by(&alice).expect(200).await, json!({ "data": [] }));
        mint_for(&alice, &json!(alice.id)).expect(201).await;
        assert_eq!(server.get("/api/v1/tokens").by(&alice).expect(200).await["data"].as_array().unwrap().len(), 1);
    }

    async fn an_organization_has_tokens_of_its_own(server: TestServer) {
        let alice = with_org(&server).await;
        let bob = member(&server, &alice, "bob", "admin").await;
        let created = mint(&server, &bob, ORG_TOKENS, "ci", &["artifact:write", "artifact:read"]).await;
        assert_eq!(created["created_by"]["handle"], "bob");
        let auth = server.service::<AuthService>();
        let org = server.get("/api/v1/accounts/acme").expect(200).await["id"].clone();
        let actor = auth.authenticate(text(&created["token"])).await.unwrap().unwrap();
        assert_eq!(actor.account_id, text(&org));

        // The one who made it is still named after leaving, and the token still works.
        server.delete("/api/v1/orgs/acme/members/bob").by(&alice).expect(204).await;
        let list = server.get(ORG_TOKENS).by(&alice).expect(200).await;
        assert_eq!(list["data"].as_array().unwrap().len(), 1);
        assert_eq!(list["data"][0]["created_by"]["handle"], "bob");
        assert!(list["data"][0].get("token").is_none() && list["data"][0].get("last_used_at").is_some());
        assert_eq!(server.get("/api/v1/tokens").by(&alice).expect(200).await, json!({ "data": [] }));

        let path = format!("{ORG_TOKENS}/{}", text(&created["id"]));
        server.delete(&path).by(&alice).expect(204).await;
        assert_eq!(server.get(ORG_TOKENS).by(&alice).expect(200).await, json!({ "data": [] }));
        assert!(auth.authenticate(text(&created["token"])).await.unwrap().is_none());
    }

    async fn a_token_of_an_organization_publishes_for_it_and_for_no_other(server: TestServer) {
        let (alice, bob) = (server.register("alice").await, server.register("bob").await);
        let tools = acme_tools(&server, &alice).await;
        let other = json!({ "handle": "other", "displayName": "Other" });
        server.post("/api/v1/orgs").by(&bob).json(other).expect(201).await;
        let product = json!({
            "slug": "other-tools", "orgHandle": "other", "name": "Tools", "summary": "Tools.", "kind": "bukkit_plugin",
        });
        server.post("/api/v1/products").by(&bob).json(product).expect(201).await;

        // No membership names the organization: the token acts as the organization itself.
        let token = mint(&server, &alice, ORG_TOKENS, "ci", &["artifact:write"]).await["token"].clone();
        upload(&server, &tools, "1.0.0").bearer(text(&token)).expect(201).await;
        upload(&server, "/api/v1/products/other-tools", "1.0.0").bearer(text(&token)).expect(404).await;
    }

    async fn only_an_admin_manages_the_tokens_of_an_organization(server: TestServer) {
        let alice = with_org(&server).await;
        let bob = member(&server, &alice, "bob", "maintainer").await;
        let mallory = server.register("mallory").await;
        let body = json!({ "name": "ci", "scopes": ["artifact:write"] });
        server.post(ORG_TOKENS).by(&bob).json(body.clone()).expect_error(403, "insufficient_role").await;
        server.get(ORG_TOKENS).by(&bob).expect_error(403, "insufficient_role").await;
        server.post(ORG_TOKENS).by(&mallory).json(body.clone()).expect_error(404, "account_not_found").await;
        server.get("/api/v1/orgs/alice/tokens").by(&alice).expect_error(404, "account_not_found").await;

        // A token publishes for its organization and governs nothing.
        let token = mint(&server, &alice, ORG_TOKENS, "ci", &["artifact:write"]).await["token"].clone();
        let rename = server.patch("/api/v1/accounts/acme").bearer(text(&token)).json(json!({ "displayName": "Mine" }));
        rename.expect_error(403, "session_required").await;
        server.post(ORG_TOKENS).bearer(text(&token)).json(body).expect_error(403, "session_required").await;
    }
}

#[tokio::test]
async fn tells_nobody_which_part_of_a_login_was_wrong() {
    let server = TestServer::with(&[]).await;
    server.register("alice").await;
    let login = async |email: &str, password: &str| {
        let body = json!({ "email": email, "password": password });
        server.post("/api/v1/auth/login").json(body).expect_error(401, "invalid_credentials").await
    };
    assert_eq!(login("alice@example.com", "wrong").await, login("nobody@example.com", PASSWORD).await);
}

#[tokio::test]
async fn limits_the_passwords_one_address_tries() {
    let server = TestServer::with(&[("TRUSTED_PROXY_HOPS", "1")]).await;
    let guess = |from: &str| {
        let body = json!({ "email": "nobody", "password": "x" });
        server.post("/api/v1/auth/login").header("x-forwarded-for", from).json(body)
    };
    for n in 0..20 {
        guess(&format!("6.6.6.{n}, 203.0.113.9")).expect(400).await;
    }
    guess("203.0.113.9").expect_error(429, "rate_limited").await;
    guess("203.0.113.10").expect(400).await;
}

#[tokio::test]
async fn closes_registration_when_told_to() {
    let server = TestServer::with(&[("REGISTRATION_ENABLED", "false")]).await;
    let request = server.post("/api/v1/auth/register").json(registration("alice"));
    request.expect_error(403, "registration_closed").await;
}

#[tokio::test]
async fn refuses_a_short_password_and_a_wrong_token_request() {
    let server = TestServer::with(&[]).await;
    let mut short = registration("bob");
    short["password"] = json!("short");
    let error = server.post("/api/v1/auth/register").json(short).expect_error(400, "validation_failed").await;
    assert!(error["details"].to_string().contains("password"));

    let alice = server.register("alice").await;
    for body in [
        json!({ "name": "bad", "scopes": ["artifact:everything"] }),
        json!({ "name": "bad", "scopes": [] }),
        json!({ "name": " ", "scopes": ["artifact:read"] }),
        json!({ "name": "bad", "scopes": ["artifact:read"], "expiresInDays": 0 }),
        json!({ "name": "bad", "scopes": ["artifact:read"], "expiresInDays": 3651 }),
    ] {
        server.post("/api/v1/tokens").by(&alice).json(body).expect_error(400, "validation_failed").await;
    }
    let body = json!({ "name": "ok", "scopes": ["artifact:read"], "expiresInDays": 7 });
    let created = server.post("/api/v1/tokens").by(&alice).json(body).expect(201).await;
    assert_eq!(created["expires_at"], json!(server.state.now().plus_days(7)));
}

#[tokio::test]
async fn refuses_every_access_token_it_did_not_sign() {
    let server = TestServer::with(&[]).await;
    let alice = server.register("alice").await;
    let parts: Vec<_> = alice.access_token.split('.').collect();
    let mut claims: Value = serde_json::from_slice(&BASE64_URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap();
    let packed = |value: &Value| BASE64_URL_SAFE_NO_PAD.encode(value.to_string());
    let signed = |claims: &Value, secret: &str| {
        encode(&Header::default(), claims, &EncodingKey::from_secret(secret.as_bytes()).unwrap()).unwrap()
    };
    let secret = server.state.config.jwt_secret.clone();
    let good = signed(&claims, &secret);
    server.get("/api/v1/me").bearer(&good).expect(200).await;

    let unsigned = format!("{}.{}.", packed(&json!({ "alg": "none", "typ": "JWT" })), parts[1]);
    let mut bad = vec![unsigned, signed(&claims, &"b".repeat(32))];
    for (claim, value) in [("aud", "some-other-service"), ("iss", "somebody"), ("sid", "x")] {
        let mut other = claims.clone();
        other[claim] = json!(value);
        bad.push(signed(&other, &secret));
    }
    claims["sub"] = json!("somebody-else");
    bad.push(format!("{}.{}.{}", parts[0], packed(&claims), parts[2]));
    bad.extend(["", "not-a-token", "a.b.c", "mcpm_tooshort"].map(str::to_owned));
    for token in bad {
        server.get("/api/v1/me").bearer(&token).expect_error(401, "unauthorized").await;
    }
}

#[tokio::test]
async fn a_scope_limits_a_token_and_no_person() {
    let server = TestServer::with(&[]).await;
    let alice = server.register("alice").await;
    let auth = server.service::<AuthService>();
    let token = mint(&server, &alice, "/api/v1/tokens", "read only", &["artifact:read"]).await["token"].clone();
    let machine = auth.authenticate(text(&token)).await.unwrap().unwrap();
    assert!(machine.require_scope(Scope::ArtifactRead).is_ok());
    assert_eq!(machine.require_scope(Scope::ArtifactWrite).unwrap_err().code(), Some("missing_scope"));
    let person = auth.authenticate(&alice.access_token).await.unwrap().unwrap();
    assert!(person.require_scope(Scope::ArtifactWrite).is_ok());
}

#[tokio::test]
async fn a_public_route_needs_no_credential_and_ignores_a_strange_one() {
    let server = TestServer::with(&[]).await;
    server.register("alice").await;
    server.get("/api/v1/accounts/alice").expect(200).await;
    server.get("/api/v1/accounts/alice").header("authorization", "Basic abc").expect(200).await;
    server.get("/api/v1/me").expect_error(401, "unauthorized").await;
}

#[tokio::test]
async fn a_session_remembers_no_address_that_is_none() {
    let server = TestServer::with(&[("TRUSTED_PROXY_HOPS", "1")]).await;
    let answer = server.post("/api/v1/auth/register").header("x-forwarded-for", &"1".repeat(46));
    let access = answer.json(registration("alice")).expect(201).await["access_token"].clone();
    let list = server.get("/api/v1/me/sessions").bearer(text(&access)).expect(200).await;
    assert!(list["data"][0].get("ip_last_seen").is_none());
}
