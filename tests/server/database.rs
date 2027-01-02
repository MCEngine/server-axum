//! The database layer answers the same on every provider.

use serde::Deserialize;
use serde_json::json;
use server_axum::db::{Db, Value, insert, migrate_to, migrate_to_latest, sql, update};
use server_axum::util::clock::Timestamp;

use crate::support::database::{TestDatabase, every_database};

fn at(text: &str) -> Timestamp {
    Timestamp::parse(text).expect("a timestamp")
}

const NOON: &str = "2026-01-01T12:00:00.123Z";

every_database! {
    async fn migrates_once(t: TestDatabase) {
        assert_eq!(migrate_to_latest(&t.db).await.unwrap(), Vec::<&str>::new());
        t.db.ping().await.unwrap();
        t.db.close().await;
        let reopened = Db::open(&t.config(&[])).unwrap();
        assert_eq!(migrate_to_latest(&reopened).await.unwrap(), Vec::<&str>::new());
        reopened.close().await;
    }

    async fn reads_back_what_it_bound(t: TestDatabase) {
        #[derive(Debug, Deserialize, PartialEq)]
        struct Email {
            id: String,
            is_primary: bool,
            verified_at: Option<Timestamp>,
            created_at: Timestamp,
        }

        let account = insert("accounts").set("id", "a").set("type", "user");
        t.db.execute(account.set("created_at", at(NOON)).set("updated_at", at(NOON))).await.unwrap();
        for (id, primary, verified) in [("e1", true, None), ("e2", false, Some(at(NOON)))] {
            let email = insert("account_emails")
                .set("id", id)
                .set("account_id", "a")
                .set("email", format!("{id}@example.com"))
                .set("is_primary", primary)
                .set("verified_at", verified)
                .set("created_at", at(NOON))
                .set("updated_at", at(NOON));
            assert_eq!(t.db.execute(email).await.unwrap(), 1);
        }
        let found = sql("select trim(id) as id, is_primary, verified_at, created_at from account_emails where is_primary = ")
            .push("?").bind(false)
            .push(" and verified_at <= ?").bind(at(NOON));
        assert_eq!(
            t.db.fetch_all::<Email>(found).await.unwrap(),
            [Email { id: "e2".into(), is_primary: false, verified_at: Some(at(NOON)), created_at: at(NOON) }]
        );

        #[derive(Deserialize)]
        struct Count {
            total: i64,
        }
        let count: Count = t.db.fetch_one(sql("select count(*) as total from account_emails")).await.unwrap();
        assert_eq!(count.total, 2);
    }

    async fn numbers_rows_and_upserts(t: TestDatabase) {
        let currency = |code: &str| {
            insert("mceconomy_currencies").set("system_code", code).set("display_name", "x")
                .set("is_transferable", true).set("created_at", at(NOON)).set("updated_at", at(NOON))
        };
        let first = t.db.insert_serial(currency("a")).await.unwrap();
        let tx = t.db.begin().await.unwrap();
        assert_eq!(tx.insert_serial(currency("b")).await.unwrap(), first + 1);
        tx.commit().await.unwrap();

        t.db.execute(currency("a").set("id", 99).or_ignore(&["system_code"])).await.unwrap();
        let renamed = insert("mceconomy_currencies").set("system_code", "b").set("display_name", "renamed")
            .set("is_transferable", false).set("created_at", at(NOON)).set("updated_at", at(NOON));
        t.db.execute(renamed.or_update(&["system_code"], &["display_name", "is_transferable"])).await.unwrap();

        let rows: Vec<serde_json::Value> = t.db
            .fetch_all(sql("select system_code, display_name, is_transferable from mceconomy_currencies order by id"))
            .await.unwrap();
        assert_eq!(serde_json::to_value(rows).unwrap(), json!([
            { "system_code": "a", "display_name": "x", "is_transferable": true },
            { "system_code": "b", "display_name": "renamed", "is_transferable": false },
        ]));

        // A row that already holds the value still counts as found.
        let same = || update("mceconomy_currencies", sql("system_code = ?").bind("a")).set("display_name", "x");
        assert_eq!(t.db.execute(same()).await.unwrap(), 1);

        let largest = insert("mceconomy_logs").set("account_type", "p".repeat(50)).set("account_uuid", "u")
            .set("scope", "s").set("currency_id", first).set("amount", i64::MAX).set("created_at", at(NOON));
        t.db.insert_serial(largest).await.unwrap();
        let row: serde_json::Value = t.db.fetch_one(sql("select amount from mceconomy_logs")).await.unwrap();
        assert_eq!(row["amount"], i64::MAX);
    }

    async fn rolls_back_what_is_not_committed(t: TestDatabase) {
        let account = |id: &str| {
            insert("accounts").set("id", id).set("type", "user").set("created_at", at(NOON)).set("updated_at", at(NOON))
        };
        let tx = t.db.begin().await.unwrap();
        tx.execute(account("gone")).await.unwrap();
        assert!(tx.begin().await.is_err());
        drop(tx);
        let tx = t.db.begin().await.unwrap();
        tx.execute(account("kept")).await.unwrap();
        tx.commit().await.unwrap();
        let ids: Vec<serde_json::Value> = t.db.fetch_all(sql("select trim(id) as id from accounts")).await.unwrap();
        assert_eq!(serde_json::to_value(ids).unwrap(), json!([{ "id": "kept" }]));
    }

    async fn stores_json_as_text_a_repository_parses(t: TestDatabase) {
        let event = insert("audit_events").set("id", "e").set("action", "x").set("subject_type", "org")
            .set("subject_id", "s").set("metadata", json!({ "a": [1, "b"] })).set("created_at", at(NOON));
        t.db.execute(event).await.unwrap();
        let row: serde_json::Value = t.db.fetch_one(sql("select metadata from audit_events")).await.unwrap();
        let text = row["metadata"].as_str().expect("text");
        assert_eq!(serde_json::from_str::<serde_json::Value>(text).unwrap(), json!({ "a": [1, "b"] }));
    }

    async fn refuses_a_reference_to_nothing(t: TestDatabase) {
        let member = insert("credentials").set("account_id", "nobody").set("password_hash", "x")
            .set("password_updated_at", at(NOON));
        if !t.enforces_references() {
            return;
        }
        let error = t.db.execute(member).await.unwrap_err();
        assert!(error.as_database_error().is_some_and(|error| error.is_foreign_key_violation()), "{error}");
    }
}

#[tokio::test]
async fn refuses_a_statement_with_a_missing_value() {
    use crate::support::database::OnDatabase;
    let t = TestDatabase::open(server_axum::config::DatabaseProvider::Sqlite).await.unwrap();
    assert!(t.db.execute(sql("delete from accounts where id = ?")).await.is_err());
    assert!(t.db.execute(sql("delete from accounts").bind(Value::Text(None))).await.is_err());
}

/// A migration that moves rows, tested by filling the schema before it.
mod data_moves {
    use super::*;
    use crate::support::database::PROVIDERS;

    async fn on_each(last: &str, fill: &[&str], check: &str, expected: serde_json::Value) {
        for provider in PROVIDERS {
            let Some(t) = TestDatabase::empty(provider).await else { continue };
            migrate_to(&t.db, last).await.unwrap();
            for statement in fill {
                t.db.execute(sql(*statement)).await.unwrap();
            }
            migrate_to_latest(&t.db).await.unwrap();
            let rows: Vec<serde_json::Value> = t.db.fetch_all(sql(check)).await.unwrap();
            assert_eq!(serde_json::to_value(rows).unwrap(), expected, "{provider:?}");
        }
    }

    #[tokio::test]
    async fn stories_of_a_player_become_stories_of_a_player_account() {
        on_each(
            "008-central-mcstory",
            &[
                "insert into mcstory_stories (id, title, content, player_uuid, source, created_at) \
                 values ('s1', 'A', 'a', 'p1', 'minecraft', '2026-01-01 00:00:00'), \
                        ('s2', 'B', 'b', null, 'minecraft', '2026-01-02 00:00:00')",
                "insert into mcstory_achievements (player_uuid, achievement_key, title, description, source, awarded_at) \
                 values ('p1', 'gatebreaker', 'G', 'g', 'minecraft', '2026-01-01 00:00:00')",
            ],
            "select trim(id) as id, account_type, account_uuid from mcstory_stories \
             union all select achievement_key, account_type, account_uuid from mcstory_achievements order by id",
            json!([
                { "id": "gatebreaker", "account_type": "player", "account_uuid": "p1" },
                { "id": "s1", "account_type": "player", "account_uuid": "p1" },
                { "id": "s2", "account_type": null, "account_uuid": null },
            ]),
        )
        .await;
    }

    #[tokio::test]
    async fn achievement_titles_move_to_one_row_per_key() {
        on_each(
            "041-plugin-log",
            &["insert into mcstory_achievements \
               (account_type, account_uuid, achievement_key, title, description, source, awarded_at) \
               values ('player', 'p1', 'gatebreaker', 'G', 'g', 'minecraft', '2026-01-01 00:00:00'), \
                      ('clan', 'p1', 'gatebreaker', 'G', 'g', 'minecraft', '2026-01-02 00:00:00')"],
            "select achievement_key, title, description from mcstory_achievement_types",
            json!([{ "achievement_key": "gatebreaker", "title": "G", "description": "g" }]),
        )
        .await;
    }

    #[tokio::test]
    async fn equipped_skills_survive_the_wider_column() {
        on_each(
            "016-world-bundles",
            &["insert into mcidentity_equipped_skills (player_uuid, slot, item_code, updated_at) \
               values ('p1', 0, 'dash', '2026-01-01 00:00:00')"],
            "select slot, item_code from mcidentity_equipped_skills",
            json!([{ "slot": 0, "item_code": "dash" }]),
        )
        .await;
    }

    #[tokio::test]
    async fn worlds_of_a_realm_come_into_its_main_universe() {
        let at = "'2026-01-01 00:00:00', '2026-01-01 00:00:00'";
        on_each(
            "028-world-drop-on-death",
            &[
                &format!("insert into mcrealm_realm_types (id, system_code, display_name, created_at, updated_at) values (1, 'global', 'G', {at})"),
                &format!("insert into mcrealm_realms (id, realm_type_id, created_at, updated_at) values ('r1', 1, {at})"),
                &format!("insert into universe_worlds (id, created_at, updated_at) values ('w1', {at})"),
                &format!("insert into universe_world_property (world_id, world_name, created_at, updated_at) values ('w1', 'farm', {at})"),
                "insert into mcrealm_realm_world (world_id, realm_id, created_at) values ('w1', 'r1', '2026-01-01 00:00:00')",
            ],
            "select w.world_id, w.world_name, u.realm_id, u.universe_name from mcrealm_universe_worlds w \
             join mcrealm_universes u on u.id = w.universe_id",
            json!([{ "world_id": "w1", "world_name": "farm", "realm_id": "r1", "universe_name": "main" }]),
        )
        .await;
    }
}
