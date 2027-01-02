//! Tests of the MCMembership routes under `/api/mcmembership`.

use futures_util::future::join_all;
use serde_json::{Value, json};

use crate::support::database::every_database;
use crate::support::server::{START, TestServer};

const ACCOUNT: &str = "11111111-2222-3333-4444-555555555555";
const PATH: &str = "/api/mcmembership/memberships";
const TITLES: &str = "/api/mcmembership/titles";
const VIP: &str = "aaaaaaaa-0000-0000-0000-000000000001";
const BUILDER: &str = "aaaaaaaa-0000-0000-0000-000000000002";

fn membership(title_id: &str, ended_time: Value) -> Value {
    json!({ "account_type": "player", "account_uuid": ACCOUNT, "title_id": title_id, "ended_time": ended_time })
}

fn title(id: &str, name: &str) -> Value {
    json!({ "id": id, "name": name, "display_name": name.to_uppercase(), "texture": null })
}

async fn create_titles(server: &TestServer) {
    for (id, name) in [(VIP, "vip"), (BUILDER, "builder")] {
        server.post(TITLES).with_master_key().json(title(id, name)).expect(200).await;
    }
}

#[tokio::test]
async fn needs_an_end_or_an_explicit_null() {
    let server = TestServer::with(&[]).await;
    let mut absent = membership(VIP, Value::Null);
    absent.as_object_mut().unwrap().shift_remove("ended_time");
    for (body, message) in [(absent, "Required"), (membership(VIP, json!("tomorrow")), "Invalid datetime")] {
        let error = server.put(PATH).with_master_key().json(body).expect_error(400, "validation_failed").await;
        assert_eq!(error["details"]["issues"], json!([{ "path": "ended_time", "message": message }]));
    }
}

every_database! {
    async fn saves_replaces_and_lists_memberships(server: TestServer) {
        create_titles(&server).await;
        let save = |id: &'static str, ended_time: Value| {
            server.put(PATH).with_master_key().json(membership(id, ended_time)).expect(200)
        };
        let vip = save(VIP, json!("2026-02-01T07:00:00+07:00")).await;
        assert_eq!(vip["membership"].to_string(), format!(
            r#"{{"account_type":"player","account_uuid":"{ACCOUNT}","title_id":"{VIP}","type":"vip","ended_time":"2026-02-01T00:00:00.000Z","updated_at":"{START}"}}"#
        ));
        save(VIP, Value::Null).await;
        save(BUILDER, Value::Null).await;

        let account = format!("account_type=player&account_uuid={ACCOUNT}");
        let find = |id: &str| server.get(&format!("{PATH}/find?{account}&title_id={id}")).with_master_key();
        assert_eq!(find(VIP).expect(200).await["membership"]["ended_time"], Value::Null);
        find(ACCOUNT).expect_error(404, "membership_not_found").await;
        server.put(PATH).with_master_key().json(membership(ACCOUNT, Value::Null)).expect_error(404, "title_not_found").await;
        let all = server.get(&format!("{PATH}?{account}")).with_master_key().expect(200).await;
        let kinds: Vec<_> = all["memberships"].as_array().unwrap().iter().map(|row| &row["type"]).collect();
        assert_eq!(kinds, ["builder", "vip"]);
    }

    async fn renames_a_title_and_deletes_only_one_nobody_holds(server: TestServer) {
        create_titles(&server).await;
        server.put(PATH).with_master_key().json(membership(VIP, Value::Null)).expect(200).await;
        server.post(TITLES).with_master_key().json(title(ACCOUNT, "vip")).expect_error(409, "title_name_taken").await;
        let rename = |name: &str| server.put(&format!("{TITLES}/{VIP}")).with_master_key().json(title(VIP, name));
        rename("builder").expect_error(409, "title_name_taken").await;
        assert_eq!(rename("gold").expect(200).await["title"]["name"], "gold");
        let holders = format!("{TITLES}/holders?id={VIP}&limit=10");
        assert_eq!(server.get(&holders).with_master_key().expect(200).await["memberships"][0]["type"], "gold");

        let delete = || server.post(&format!("{TITLES}/delete")).with_master_key().json(json!({ "id": VIP }));
        assert_eq!(delete().expect(200).await["deleted"], false);
        server.post(&format!("{PATH}/archive")).with_master_key().json(membership(VIP, Value::Null)).expect(200).await;
        assert_eq!(delete().expect(200).await["deleted"], true);
        let left = server.get(TITLES).with_master_key().expect(200).await;
        assert_eq!(left["titles"].as_array().unwrap().len(), 1);
    }

    async fn archives_a_membership_once_however_many_servers_ask(server: TestServer) {
        create_titles(&server).await;
        let ended = json!("2025-12-31T00:00:00.000Z");
        server.put(PATH).with_master_key().json(membership(VIP, ended.clone())).expect(200).await;
        server.put(PATH).with_master_key().json(membership(BUILDER, Value::Null)).expect(200).await;
        let expire = || {
            let path = format!("{PATH}/expire");
            let request = server.post(&path).with_master_key().json(json!({}));
            async { request.expect(200).await["memberships"].as_array().unwrap().len() }
        };
        let archived = join_all((0..5).map(|_| expire())).await;
        assert_eq!(archived.iter().sum::<usize>(), 1);
        assert_eq!(expire().await, 0);
        let receipts = server.get(&format!("{PATH}/history?title_id={VIP}")).with_master_key().expect(200).await;
        assert_eq!(receipts["receipts"], json!([{
            "account_type": "player", "account_uuid": ACCOUNT, "title_id": VIP, "title": "vip", "received_at": START,
            "ends_at": ended, "ended_at": ended, "end_reason": "expired", "given_by": null,
        }]));
    }

    async fn keeps_every_time_an_account_got_a_title(server: TestServer) {
        create_titles(&server).await;
        let give = |ended_time: Value| {
            let mut body = membership(VIP, ended_time);
            body["given_by"] = json!("Alex");
            server.put(PATH).with_master_key().json(body).expect(200)
        };
        give(json!("2099-01-01T00:00:00.000Z")).await;
        give(Value::Null).await;
        server.post(&format!("{PATH}/archive")).with_master_key().json(membership(VIP, Value::Null)).expect(200).await;
        give(Value::Null).await;
        server.put(PATH).with_master_key().json(membership(BUILDER, Value::Null)).expect(200).await;

        let account = format!("account_type=player&account_uuid={ACCOUNT}");
        let history = server.get(&format!("{PATH}/history?{account}&title_id={VIP}")).with_master_key().expect(200).await;
        let ends: Vec<_> = history["receipts"].as_array().unwrap().iter().map(|row| &row["end_reason"]).collect();
        assert_eq!(ends, [&json!(null), &json!("revoked"), &json!("replaced")]);
        assert_eq!(history["receipts"][0]["given_by"], "Alex");

        let counts = server.get(&format!("{PATH}/counts?{account}")).with_master_key().expect(200).await;
        assert_eq!(counts["counts"][0], json!({
            "account_type": "player", "account_uuid": ACCOUNT, "title_id": VIP, "title": "vip", "times": 3,
            "first_at": START, "last_at": START,
        }));
        assert_eq!(counts["counts"][1]["times"], 1);
        assert_eq!(server.get(&format!("{PATH}/history?limit=2")).with_master_key().expect(200).await["receipts"]
            .as_array().unwrap().len(), 2);
    }
}
