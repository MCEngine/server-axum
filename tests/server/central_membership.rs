//! Tests of the MCMembership routes under `/api/mcmembership`.

use futures_util::future::join_all;
use serde_json::{Value, json};
use server_axum::db::sql;

use crate::support::database::every_database;
use crate::support::server::{START, TestServer};

const ACCOUNT: &str = "11111111-2222-3333-4444-555555555555";
const PATH: &str = "/api/mcmembership/memberships";

fn membership(kind: &str, ended_time: Value) -> Value {
    json!({ "account_type": "player", "account_uuid": ACCOUNT, "type": kind, "ended_time": ended_time })
}

#[tokio::test]
async fn needs_an_end_or_an_explicit_null() {
    let server = TestServer::with(&[]).await;
    let mut absent = membership("vip", Value::Null);
    absent.as_object_mut().unwrap().shift_remove("ended_time");
    for (body, message) in [(absent, "Required"), (membership("vip", json!("tomorrow")), "Invalid datetime")] {
        let error = server.put(PATH).with_master_key().json(body).expect_error(400, "validation_failed").await;
        assert_eq!(error["details"]["issues"], json!([{ "path": "ended_time", "message": message }]));
    }
}

every_database! {
    async fn saves_replaces_and_lists_memberships(server: TestServer) {
        let save = |kind: &'static str, ended_time: Value| {
            server.put(PATH).with_master_key().json(membership(kind, ended_time)).expect(200)
        };
        let vip = save("vip", json!("2026-02-01T07:00:00+07:00")).await;
        assert_eq!(vip["membership"].to_string(), format!(
            r#"{{"account_type":"player","account_uuid":"{ACCOUNT}","type":"vip","ended_time":"2026-02-01T00:00:00.000Z","updated_at":"{START}"}}"#
        ));
        save("vip", Value::Null).await;
        save("builder", Value::Null).await;

        let account = format!("account_type=player&account_uuid={ACCOUNT}");
        let find = |kind: &str| server.get(&format!("{PATH}/find?{account}&type={kind}")).with_master_key();
        assert_eq!(find("vip").expect(200).await["membership"]["ended_time"], Value::Null);
        find("nobody").expect_error(404, "membership_not_found").await;
        let all = server.get(&format!("{PATH}?{account}")).with_master_key().expect(200).await;
        let kinds: Vec<_> = all["memberships"].as_array().unwrap().iter().map(|row| &row["type"]).collect();
        assert_eq!(kinds, ["builder", "vip"]);
    }

    async fn archives_a_membership_once_however_many_servers_ask(server: TestServer) {
        let ended = json!("2025-12-31T00:00:00.000Z");
        server.put(PATH).with_master_key().json(membership("vip", ended.clone())).expect(200).await;
        let archive = || {
            let path = format!("{PATH}/archive");
            let request = server.post(&path).with_master_key().json(membership("vip", Value::Null));
            async { request.expect(200).await["archived"] == true }
        };
        let archived = join_all((0..5).map(|_| archive())).await;
        assert_eq!(archived.iter().filter(|archived| **archived).count(), 1);
        assert!(!archive().await);
        let rows = sql("select account_uuid, type, ended_at, archived_at from mcmembership_archived");
        let rows: Vec<Value> = server.state.db.fetch_all(rows).await.unwrap();
        assert_eq!(rows, [json!({ "account_uuid": ACCOUNT, "type": "vip", "ended_at": ended, "archived_at": START })]);
    }
}
