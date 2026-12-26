//! Tests of `central::access`: the decision, and the rules of a world in both families.

use futures_util::future::join_all;
use serde_json::{Value, json};
use server_axum::modules::central::access::{AccessQuestion, AccessRule};
use server_axum::modules::central::http::AccountKey;

use crate::support::database::every_database;
use crate::support::server::TestServer;

const PLAYER: &str = "11111111-2222-3333-4444-555555555555";
const OTHER: &str = "99999999-2222-3333-4444-555555555555";
const WORLD: &str = "cccccccc-3333-0000-0000-000000000003";
const FAMILIES: [&str; 2] = ["/api/mcmultiverse", "/api/mcrealm"];

fn player(uuid: &str) -> AccountKey {
    AccountKey { account_type: "player".to_owned(), account_uuid: uuid.to_owned() }
}

fn require(membership_type: &str) -> AccessRule {
    AccessRule::Require { membership_type: membership_type.to_owned() }
}

fn decide(is_open: bool, rules: &[AccessRule], uuid: &str, membership: Option<&str>) -> Value {
    AccessQuestion { is_open, rules, account: &player(uuid), membership }.decide().view()
}

#[test]
fn refuses_everyone_while_closed() {
    let decision = decide(false, &[], PLAYER, None);
    assert_eq!(decision["allowed"], false);
    assert_eq!(decision["reason"], "closed");
}

#[test]
fn is_open_to_all_with_no_require_rule() {
    assert_eq!(decide(true, &[], PLAYER, None), json!({ "allowed": true, "via": "open" }));
}

#[test]
fn asks_for_one_of_the_required_membership_types() {
    let rules = [require("premium"), require("vip")];
    let refused = json!({
        "allowed": false,
        "reason": "membership_required",
        "required_membership": ["premium", "vip"],
    });
    assert_eq!(decide(true, &rules, PLAYER, None), refused);
    assert_eq!(decide(true, &rules, PLAYER, Some("vip")), json!({ "allowed": true, "via": "membership" }));
}

#[test]
fn lets_an_allowed_account_past_the_requirement_and_a_denied_one_never() {
    let rules = [require("premium"), AccessRule::Allow(player(PLAYER)), AccessRule::Deny(player(OTHER))];
    assert_eq!(decide(true, &rules, PLAYER, None), json!({ "allowed": true, "via": "allowed" }));
    let denied = decide(true, &rules, OTHER, Some("premium"));
    assert_eq!(denied["allowed"], false);
    assert_eq!(denied["reason"], "denied");
}

/// The path of a new world.
async fn create_world(server: &TestServer, base: &str) -> String {
    let path = format!("{base}/worlds/{WORLD}");
    server.put(&path).with_master_key().json(json!({ "world_name": "arena" })).expect(200).await;
    path
}

async fn access(server: &TestServer, world: &str, uuid: &str) -> Value {
    let answer = server.get(&format!("{world}/access/player/{uuid}")).with_master_key().expect(200).await;
    answer["access"].clone()
}

async fn opens_and_closes(server: &TestServer, base: &str) {
    let world = create_world(server, base).await;
    let post = |path: String| server.post(&path).with_master_key();
    assert_eq!(server.get(&world).with_master_key().expect(200).await["world"]["status"], "open");
    post(format!("{world}/close")).expect(200).await;
    assert_eq!(access(server, &world, PLAYER).await["reason"], "closed");
    post(format!("{world}/open")).expect(200).await;
    assert_eq!(access(server, &world, PLAYER).await, json!({ "allowed": true, "via": "open" }));
    server.delete(&world).with_master_key().expect(404).await;
    let unknown = format!("{base}/worlds/dddddddd-0000-0000-0000-000000000000/close");
    post(unknown).expect_error(404, "world_not_found").await;
}

async fn changes_rules(server: &TestServer, base: &str) {
    let world = create_world(server, base).await;
    let path = format!("{world}/access/rules");
    let deny = json!({ "rule": "deny", "account_type": "player", "account_uuid": PLAYER });
    let allow = json!({ "rule": "allow", "account_type": "player", "account_uuid": OTHER });
    let premium = json!({ "rule": "require", "membership_type": "premium" });

    let add = |rule: &Value| server.post(&path).with_master_key().json(rule.clone());
    assert_eq!(add(&deny).expect(201).await, json!({ "added": true, "rules": [deny.clone()] }));
    assert_eq!(add(&deny).expect(200).await["added"], false);
    assert_eq!(access(server, &world, PLAYER).await["reason"], "denied");
    assert_eq!(access(server, &world, OTHER).await["allowed"], true);
    let removed = server.delete(&path).with_master_key().json(deny).expect(200).await;
    assert_eq!(removed, json!({ "removed": true, "rules": [] }));

    let replace = |rules: Value| server.put(&path).with_master_key().json(json!({ "rules": rules })).expect(200);
    assert_eq!(
        replace(json!([premium, allow, premium])).await,
        json!({ "rules": [premium, allow] }),
        "a rule sent twice"
    );
    let refused = access(server, &world, PLAYER).await;
    assert_eq!(refused["reason"], "membership_required");
    assert_eq!(refused["required_membership"], json!(["premium"]));
    assert_eq!(access(server, &world, OTHER).await, json!({ "allowed": true, "via": "allowed" }));
    let id = world.rsplit('/').next();
    let mut placed = [premium, allow];
    placed.iter_mut().for_each(|rule| rule["place_id"] = json!(id));
    let all = server.get(&format!("{base}/world-access-rules")).with_master_key();
    assert_eq!(all.expect(200).await, json!({ "access_rules": placed }));
    replace(json!([])).await;
    assert_eq!(server.get(&path).with_master_key().expect(200).await["rules"], json!([]));
}

async fn refuses_malformed(server: &TestServer, base: &str) {
    let path = format!("{}/access/rules", create_world(server, base).await);
    for rule in [
        json!({ "rule": "require" }),
        json!({ "rule": "allow", "membership_type": "premium" }),
        json!({ "rule": "require", "membership_type": "premium", "extra": 1 }),
    ] {
        server.post(&path).with_master_key().json(rule).expect_error(400, "validation_failed").await;
    }
}

every_database! {
    async fn opens_and_closes_a_world_and_never_deletes_it(server: TestServer) {
        for base in FAMILIES {
            opens_and_closes(&server, base).await;
        }
    }

    async fn adds_lists_removes_and_replaces_rules(server: TestServer) {
        for base in FAMILIES {
            changes_rules(&server, base).await;
        }
    }

    async fn keeps_the_order_rules_were_sent_in(server: TestServer) {
        let path = format!("{}/access/rules", create_world(&server, FAMILIES[0]).await);
        let rules: Vec<_> =
            (0..20).map(|n| json!({ "rule": "require", "membership_type": format!("rank{n}") })).collect();
        let replaced = server.put(&path).with_master_key().json(json!({ "rules": rules })).expect(200).await;
        assert_eq!(replaced["rules"], json!(rules));
    }

    async fn stores_a_rule_once_when_it_is_added_many_times_at_once(server: TestServer) {
        let path = format!("{}/access/rules", create_world(&server, FAMILIES[0]).await);
        let premium = json!({ "rule": "require", "membership_type": "premium" });
        let add = |_| server.post(&path).with_master_key().json(premium.clone()).send();
        let answers = join_all((0..8).map(add)).await;
        assert_eq!(answers.iter().filter(|answer| answer.status == 201).count(), 1);
        assert_eq!(answers.iter().filter(|answer| answer.status == 200).count(), 7);
        let held = server.get(&path).with_master_key().expect(200).await;
        assert_eq!(held["rules"], json!([premium]));
    }
}

#[tokio::test]
async fn refuses_a_malformed_rule() {
    let server = TestServer::with(&[]).await;
    for base in FAMILIES {
        refuses_malformed(&server, base).await;
    }
}
