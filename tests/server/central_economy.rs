//! Tests of `/api/economy`, `/api/economy/market` and `/api/economy/slayerrewards`.

use futures_util::future::join_all;
use serde_json::{Value, json};
use server_axum::db::sql;

use crate::support::database::every_database;
use crate::support::server::{START, TestServer};

const ACCOUNT: &str = "11111111-2222-3333-4444-555555555555";
const PLAYER: &str = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";
const NOBODY: &str = "00000000-0000-0000-0000-000000000000";

/// An action with an account in it.
fn on_account(action: &str, rest: Value) -> Value {
    let mut body = json!({ "action": action, "account_type": "player", "account_uuid": ACCOUNT });
    body.as_object_mut().unwrap().extend(rest.as_object().unwrap().clone());
    body
}

async fn economy(server: &TestServer, body: Value) -> Value {
    server.post("/api/economy").with_master_key().json(body).expect(200).await
}

async fn market(server: &TestServer, body: Value) -> Value {
    server.post("/api/economy/market").with_master_key().json(body).expect(200).await
}

async fn slayer(server: &TestServer, body: Value) -> Value {
    server.post("/api/economy/slayerrewards").with_master_key().json(body).expect(200).await
}

async fn add_currency(server: &TestServer, code: &str, name: &str, transferable: bool) -> Value {
    let body = json!({
        "action": "create_currency", "system_code": code, "display_name": name, "is_transferable": transferable,
    });
    economy(server, body).await["currency"].clone()
}

async fn balance(server: &TestServer) -> Value {
    economy(server, on_account("get_wallet", json!({ "currency_id": 1 }))).await["wallet"]["amount"].clone()
}

#[tokio::test]
async fn needs_the_shared_secret_and_leaves_the_api_beside_it_alone() {
    let server = TestServer::with(&[]).await;
    let body = json!({ "action": "get_currencies" });
    server.post("/api/economy").json(body).expect_error(401, "invalid_server_token").await;
    server.get("/api/v1/meta").expect(200).await;
}

#[tokio::test]
async fn names_an_action_it_does_not_know() {
    let server = TestServer::with(&[]).await;
    let known = [
        (
            "/api/economy",
            json!([
                "create_account",
                "get_account",
                "create_currency",
                "get_currencies",
                "get_wallet",
                "set_wallet",
                "insert_log"
            ]),
        ),
        ("/api/economy/market", json!(["save_item", "get_item", "get_items", "list_markets", "delete_item"])),
        ("/api/economy/slayerrewards", json!(["log_kill", "log_reward", "get_kills", "get_rewards"])),
    ];
    for (path, known) in known {
        let send = server.post(path).with_master_key().json(json!({ "action": "print_money" }));
        let error = send.expect_error(400, "unknown_action").await;
        assert_eq!(error["message"], "Unknown action: print_money.");
        assert_eq!(error["details"], json!({ "known": known }));
    }
}

#[tokio::test]
async fn refuses_an_amount_outside_a_java_long_and_a_currency_that_does_not_exist() {
    let server = TestServer::with(&[]).await;
    add_currency(&server, "coin", "Coin", true).await;
    let set = |amount: Value| {
        let body = on_account("set_wallet", json!({ "currency_id": 1, "amount": amount }));
        server.post("/api/economy").with_master_key().json(body)
    };
    for (amount, message) in [
        (json!("9223372036854775808"), "Out of range."),
        (json!("1.5"), "Invalid input"),
        (json!(1.5), "Expected integer, received float"),
        (Value::Null, "Invalid input"),
    ] {
        let error = set(amount).expect_error(400, "validation_failed").await;
        assert_eq!(error["details"]["issues"], json!([{ "path": "amount", "message": message }]));
    }
    let unknown = on_account("get_wallet", json!({ "currency_id": 9 }));
    let error = server.post("/api/economy").with_master_key().json(unknown);
    assert_eq!(error.expect_error(404, "currency_not_found").await["message"], "No currency 9.");
}

every_database! {
    async fn creates_an_account_once(server: TestServer) {
        let account = json!({
            "account_type": "player", "account_uuid": ACCOUNT, "created_at": START, "updated_at": START,
        });
        for _ in 0..2 {
            assert_eq!(economy(&server, on_account("create_account", json!({}))).await, json!({ "account": account }));
            server.clock.set(server.state.now().plus_days(1));
        }
        assert_eq!(economy(&server, on_account("get_account", json!({}))).await, json!({ "account": account }));
        let nobody = on_account("get_account", json!({ "account_uuid": NOBODY }));
        assert_eq!(economy(&server, nobody).await, json!({ "account": null }));
    }

    async fn numbers_currencies_and_updates_one_registered_again(server: TestServer) {
        let coin = add_currency(&server, "coin", "Coin", true).await;
        assert_eq!(coin, json!({
            "id": 1, "system_code": "coin", "display_name": "Coin", "is_transferable": true,
            "created_at": START, "updated_at": START,
        }));
        let again = add_currency(&server, "coin", "Gold", false).await;
        assert_eq!((&again["id"], &again["display_name"], &again["is_transferable"]), (&json!(1), &json!("Gold"), &json!(false)));
        // A currency registered again uses up no number.
        assert_eq!(add_currency(&server, "gem", "Gem", false).await["id"], 2);

        let all = economy(&server, json!({ "action": "get_currencies" })).await;
        let codes: Vec<_> = all["currencies"].as_array().unwrap().iter().map(|row| &row["system_code"]).collect();
        assert_eq!(codes, ["coin", "gem"]);
    }

    async fn opens_a_wallet_at_zero_and_keeps_every_long_exact(server: TestServer) {
        add_currency(&server, "coin", "Coin", true).await;
        // The type is as long as the plugins allow one to be.
        let clan = "c".repeat(50);
        let opened = on_account("get_wallet", json!({ "account_type": clan, "currency_id": 1 }));
        assert_eq!(economy(&server, opened).await, json!({ "wallet": {
            "account_type": clan, "account_uuid": ACCOUNT, "currency_id": 1, "amount": "0",
            "created_at": START, "updated_at": START,
        } }));
        assert_eq!(balance(&server).await, "0");

        for amount in ["9007199254740993", "9223372036854775807", "-9223372036854775808", "-1"] {
            let set = on_account("set_wallet", json!({ "currency_id": 1, "amount": amount }));
            assert_eq!(economy(&server, set).await["wallet"]["amount"], amount);
            assert_eq!(balance(&server).await, amount);
        }
        let number = on_account("set_wallet", json!({ "currency_id": 1, "amount": 9_007_199_254_740_993_i64 }));
        assert_eq!(economy(&server, number).await["wallet"]["amount"], "9007199254740993");
    }

    async fn two_servers_open_and_write_one_new_wallet_at_once(server: TestServer) {
        add_currency(&server, "coin", "Coin", true).await;
        let write = |n: i64| {
            let server = &server;
            async move {
                let set = on_account("set_wallet", json!({ "currency_id": 1, "amount": n.to_string() }));
                let (written, read) = tokio::join!(economy(server, set), balance(server));
                // Each writer is told its own balance, and a reader never one nobody wrote.
                assert_eq!(written["wallet"]["amount"], n.to_string());
                read.as_str().unwrap().parse::<i64>().unwrap()
            }
        };
        let read = join_all((1..=12).map(write)).await;
        assert!(read.iter().all(|amount| (0..=12).contains(amount)), "{read:?}");
        // Opening it never puts it back to zero.
        assert_ne!(balance(&server).await, "0");

        let ids = join_all((0..6).map(|_| add_currency(&server, "gem", "Gem", true))).await;
        assert!(ids.iter().all(|currency| currency["id"] == ids[0]["id"]));
    }

    async fn records_a_ledger_entry(server: TestServer) {
        let entry = on_account("insert_log", json!({
            "scope": "DEPOSIT", "currency_id": 1, "amount": "9223372036854775807", "transaction_uuid": null,
            "reference_type": "market", "reference_id": "shop:3",
        }));
        assert_eq!(economy(&server, entry).await, json!({ "success": true }));
        let row: Value = server.state.db.fetch_one(sql("select * from mceconomy_logs")).await.unwrap();
        assert_eq!(row, json!({
            "id": 1, "account_type": "player", "account_uuid": ACCOUNT, "scope": "DEPOSIT", "currency_id": 1,
            "amount": i64::MAX, "transaction_uuid": null, "reference_type": "market", "reference_id": "shop:3",
            "created_at": START,
        }));
    }

    async fn saves_replaces_lists_and_deletes_market_items(server: TestServer) {
        let item = |market: &str, index: i64, price: &str| json!({
            "action": "save_item", "market_name": market, "item_index": index, "metadata": "x".repeat(70_000),
            "buy_price": price, "sell_price": "-1", "currency": "coin", "amount": 1,
        });
        for saved in [item("tools", 2, "100"), item("tools", 1, "100"), item("tools", 1, "150"), item("food", 0, "1")] {
            assert_eq!(market(&server, saved).await, json!({ "success": true }));
        }
        let items = market(&server, json!({ "action": "get_items", "market_name": "tools" })).await;
        let first = json!({
            "market_name": "tools", "item_index": 1, "metadata": "x".repeat(70_000), "buy_price": "150",
            "sell_price": "-1", "currency": "coin", "amount": 1,
        });
        assert_eq!(items["items"].as_array().unwrap().len(), 2);
        assert_eq!(items["items"][0], first);
        assert_eq!(items["items"][1]["item_index"], 2);
        assert_eq!(market(&server, json!({ "action": "list_markets" })).await, json!({ "markets": ["food", "tools"] }));

        let one = |action: &str, index: i64| json!({ "action": action, "market_name": "tools", "item_index": index });
        assert_eq!(market(&server, one("get_item", 1)).await, json!({ "item": first }));
        assert_eq!(market(&server, one("get_item", 9)).await, json!({ "item": null }));
        assert_eq!(market(&server, one("delete_item", 1)).await, json!({ "success": true }));
        assert_eq!(market(&server, one("delete_item", 1)).await, json!({ "success": false }));
    }

    async fn logs_kills_and_rewards_with_the_newest_first(server: TestServer) {
        for mob in ["ZOMBIE", "SKELETON", "CREEPER"] {
            let kill = json!({
                "action": "log_kill", "player_uuid": PLAYER, "mob_type": mob, "world": "world", "x": 1.5, "y": 64, "z": -3.0,
            });
            assert_eq!(slayer(&server, kill).await, json!({ "success": true }));
        }
        let reward = json!({
            "action": "log_reward", "player_uuid": PLAYER, "mob_type": "ZOMBIE", "currency": "coin", "amount": "7",
        });
        slayer(&server, reward).await;

        let kills = slayer(&server, json!({ "action": "get_kills", "player_uuid": PLAYER, "limit": 2 })).await;
        assert_eq!(kills["kills"].as_array().unwrap().len(), 2);
        assert_eq!(kills["kills"][1]["mob_type"], "SKELETON");
        // A whole number has no fraction in the answer.
        assert_eq!(kills["kills"][0].to_string(), format!(
            r#"{{"player_uuid":"{PLAYER}","mob_type":"CREEPER","world":"world","x":1.5,"y":64,"z":-3,"created_at":"{START}"}}"#
        ));
        let rewards = slayer(&server, json!({ "action": "get_rewards", "player_uuid": PLAYER })).await;
        assert_eq!(rewards, json!({ "rewards": [{
            "player_uuid": PLAYER, "mob_type": "ZOMBIE", "currency": "coin", "amount": "7", "created_at": START,
        }] }));
    }
}
