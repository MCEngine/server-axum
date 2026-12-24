//! Tests of `auth`.

use server_axum::modules::auth::{AuthService, Credential, Device, NewApiToken};

use crate::support::database::every_database;
use crate::support::server::{PASSWORD, TestServer};

every_database! {
    async fn a_refresh_token_works_once_and_a_reused_one_ends_every_session(server: TestServer) {
        let alice = server.register("alice").await;
        let auth = server.service::<AuthService>();
        assert!(auth.authenticate(&alice.access_token).await.unwrap().is_some());

        let next = auth.refresh(&alice.refresh_token).await.unwrap();
        assert_eq!(auth.refresh(&alice.refresh_token).await.unwrap_err().code(), Some("invalid_refresh_token"));
        let other = auth.login("alice@example.com", PASSWORD, Device::default()).await.unwrap();
        auth.logout(&next.session_id).await.unwrap();
        assert!(auth.authenticate(&next.access_token).await.unwrap().is_none());

        assert_eq!(auth.refresh(&next.refresh_token).await.unwrap_err().code(), Some("refresh_token_reused"));
        assert!(auth.authenticate(&other.access_token).await.unwrap().is_none());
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
}

#[tokio::test]
async fn tells_nobody_which_part_of_a_login_was_wrong() {
    let server = TestServer::with(&[]).await;
    server.register("alice").await;
    let auth = server.service::<AuthService>();
    for (email, password) in [("alice@example.com", "wrong"), ("nobody@example.com", PASSWORD)] {
        let error = auth.login(email, password, Device::default()).await.unwrap_err();
        assert_eq!(error.code(), Some("invalid_credentials"));
    }
}
