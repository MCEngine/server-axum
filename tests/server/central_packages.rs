//! Tests of the MCPackage routes under `/api/mcpackage`.

use serde_json::{Value, json};

use crate::support::database::every_database;
use crate::support::server::TestServer;

const PATH: &str = "/api/mcpackage/servers/aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee/packages";

async fn record(server: &TestServer, package: Value) {
    server.put(PATH).with_master_key().json(package).expect(204).await;
}

async fn packages(server: &TestServer, path: &str) -> Value {
    server.get(path).with_master_key().expect(200).await["packages"].clone()
}

every_database! {
    async fn records_packages_per_server_by_platform_and_project(server: TestServer) {
        for version in ["6.5.1", "6.6.0"] {
            let package = json!({
                "platform": "GitHub", "project_id": "MCPaimon/mcagents", "version": version, "file_name": "a.jar",
                "installed_at": "2026-01-01T00:00:00Z",
            });
            record(&server, package).await;
        }
        record(&server, json!({ "platform": "modrinth", "project_id": "abc" })).await;
        let github = json!({
            "platform": "github", "project_id": "MCPaimon/mcagents", "version_id": "", "version": "6.6.0",
            "file_name": "a.jar", "installed_at": "2026-01-01T00:00:00Z",
        });
        let modrinth = json!({
            "platform": "modrinth", "project_id": "abc", "version_id": "", "version": "", "file_name": "", "installed_at": "",
        });
        assert_eq!(packages(&server, PATH).await, json!([github, modrinth]));
        assert_eq!(packages(&server, &format!("{PATH}?platform=GitHub")).await, json!([github]));
        let other = "/api/mcpackage/servers/bbbbbbbb-bbbb-cccc-dddd-eeeeeeeeeeee/packages";
        assert_eq!(packages(&server, other).await, json!([]));
    }

    async fn removes_one_record_also_when_it_is_gone_already(server: TestServer) {
        for platform in ["github", "modrinth"] {
            record(&server, json!({ "platform": platform, "project_id": "MCPaimon/mcagents" })).await;
        }
        let path = format!("{PATH}?platform=GitHub&project_id=MCPaimon%2Fmcagents");
        for _ in 0..2 {
            server.delete(&path).with_master_key().expect(204).await;
        }
        let left = packages(&server, PATH).await;
        assert_eq!(left.as_array().unwrap().len(), 1);
        assert_eq!(left[0]["platform"], "modrinth");
        let vague = server.delete(&format!("{PATH}?platform=github")).with_master_key();
        vague.expect_error(400, "validation_failed").await;
    }
}
