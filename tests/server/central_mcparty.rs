//! Tests of `central::mcparty`, as `CentralPartyStore` of the plugin calls it.

use futures_util::future::join_all;
use serde_json::{Value, json};

use crate::support::database::every_database;
use crate::support::server::TestServer;

const PARTIES: &str = "/api/mcparty/parties";
const RED: &str = "11111111-2222-3333-4444-000000000001";
const BLUE: &str = "11111111-2222-3333-4444-000000000002";
const STEVE: &str = "11111111-2222-3333-4444-00000000000a";
const ALEX: &str = "11111111-2222-3333-4444-00000000000b";
const ZOE: &str = "11111111-2222-3333-4444-00000000000c";

async fn outcome(server: &TestServer, method: &str, path: &str, body: Value) -> String {
    let path = format!("{PARTIES}{path}");
    let request = match method {
        "POST" => server.post(&path),
        "PUT" => server.put(&path),
        _ => server.delete(&path),
    };
    let answer = request.with_master_key().json(body).expect(200).await;
    answer["outcome"].as_str().expect("an outcome").to_owned()
}

async fn create(server: &TestServer, id: &str, name: &str, leader: &str) -> String {
    let body = json!({ "id": id, "name": name, "leader": { "player": leader, "name": "Leader" } });
    outcome(server, "POST", "", body).await
}

async fn join(server: &TestServer, party: &str, player: &str) -> String {
    outcome(server, "PUT", &format!("/{party}/members/{player}"), json!({ "name": "member", "maxMembers": 2 })).await
}

async fn names(server: &TestServer, query: &str) -> Vec<String> {
    let body = server.get(&format!("{PARTIES}?{query}")).with_master_key().expect(200).await;
    let rows = body["parties"].as_array().expect("a list").iter();
    rows.map(|party| party["name"].as_str().expect("a name").to_owned()).collect()
}

every_database! {
    async fn keeps_names_and_players_unique(server: TestServer) {
        assert_eq!(create(&server, RED, "red-team", STEVE).await, "done");
        assert_eq!(create(&server, BLUE, "red-team", ALEX).await, "name_taken");
        assert_eq!(create(&server, BLUE, "blue", STEVE).await, "in_party");
        assert_eq!(create(&server, BLUE, "blue", ALEX).await, "done");
        let rename = json!({ "leader": ALEX, "name": "red-team" });
        assert_eq!(outcome(&server, "PUT", &format!("/{BLUE}/name"), rename).await, "name_taken");
        let rename = json!({ "leader": STEVE, "name": "green" });
        assert_eq!(outcome(&server, "PUT", &format!("/{BLUE}/name"), rename).await, "changed");
        let same = json!({ "leader": ALEX, "name": "blue" });
        assert_eq!(outcome(&server, "PUT", &format!("/{BLUE}/name"), same).await, "done");
        assert_eq!(names(&server, "").await, ["blue", "red-team"]);
        assert_eq!(names(&server, "search=e&limit=1").await, ["blue"]);
        assert_eq!(names(&server, "search=_").await, [""; 0]);
        assert_eq!(names(&server, &format!("player={ALEX}")).await, ["blue"]);
        assert_eq!(names(&server, "name=red-team").await, ["red-team"]);
        assert_eq!(names(&server, "name=red").await, [""; 0]);
    }

    async fn only_a_member_becomes_the_leader(server: TestServer) {
        create(&server, RED, "red", STEVE).await;
        let transfer = async |from: &str, to: &str| {
            outcome(&server, "PUT", &format!("/{RED}/leader"), json!({ "leader": from, "member": to })).await
        };
        assert_eq!(transfer(STEVE, ALEX).await, "changed");
        assert_eq!(join(&server, RED, ALEX).await, "done");
        assert_eq!(join(&server, RED, ALEX).await, "in_party");
        assert_eq!(join(&server, RED, ZOE).await, "full");
        assert_eq!(join(&server, BLUE, ZOE).await, "changed");
        assert_eq!(transfer(ALEX, ALEX).await, "changed");
        assert_eq!(transfer(STEVE, ALEX).await, "done");
        let leave = async |player: &str| {
            let path = format!("{PARTIES}/{RED}/members/{player}");
            server.delete(&path).with_master_key().expect(200).await["outcome"].clone()
        };
        assert_eq!(leave(ALEX).await, "changed");
        assert_eq!(leave(STEVE).await, "done");
        let renamed = server.put(&format!("/api/mcparty/players/{ALEX}")).with_master_key();
        renamed.json(json!({ "name": "Alex2" })).expect(204).await;
        let party = server.get(PARTIES).with_master_key().expect(200).await;
        assert_eq!(party, json!({ "parties": [{
            "id": RED, "name": "red", "leader": ALEX, "members": [{ "player": ALEX, "name": "Alex2" }],
        }] }));
    }

    async fn a_disbanded_party_frees_its_name(server: TestServer) {
        create(&server, RED, "red", STEVE).await;
        join(&server, RED, ALEX).await;
        let disband = async |leader: &str| outcome(&server, "DELETE", &format!("/{RED}"), json!({ "leader": leader })).await;
        let returns = async |heirs: Value| {
            server.post("/api/mcparty/returns").with_master_key().json(json!({ "heirs": heirs })).expect(200).await
        };
        assert_eq!(disband(ALEX).await, "changed");
        assert_eq!(returns(json!([STEVE])).await, json!({ "returns": [] }));
        assert_eq!(disband(STEVE).await, "done");
        assert_eq!(disband(STEVE).await, "changed");
        assert_eq!(create(&server, BLUE, "red", ALEX).await, "done");
        assert_eq!(returns(json!([])).await, json!({ "returns": [] }));
        assert_eq!(returns(json!([ALEX, STEVE])).await, json!({ "returns": [{ "party": RED, "heir": STEVE }] }));
        server.delete(&format!("/api/mcparty/returns/{RED}")).with_master_key().expect(204).await;
        assert_eq!(returns(json!([STEVE])).await, json!({ "returns": [] }));
    }

    async fn never_holds_too_many(server: TestServer) {
        create(&server, RED, "red", STEVE).await;
        let players: Vec<_> = (10..18).map(|number| format!("11111111-2222-3333-4444-0000000000{number}")).collect();
        let outcomes = join_all(players.iter().map(|player| join(&server, RED, player))).await;
        assert_eq!(outcomes.iter().filter(|outcome| *outcome == "done").count(), 1, "{outcomes:?}");
    }
}

#[tokio::test]
async fn refuses_a_wrong_name_and_another_scope() {
    let server = TestServer::with(&[]).await;
    for name in ["Red", "red_team", "a--b", ""] {
        let body = json!({ "id": RED, "name": name, "leader": { "player": STEVE, "name": "Steve" } });
        server.post(PARTIES).with_master_key().json(body).expect_error(400, "validation_failed").await;
    }
    let other = server.issue_central_key("other", &["mcrealm"]).await;
    server.get(PARTIES).signed_by(&other).expect_error(403, "scope_denied").await;
    let own = server.issue_central_key("own", &["mcparty"]).await;
    server.get(PARTIES).signed_by(&own).expect(200).await;
}
