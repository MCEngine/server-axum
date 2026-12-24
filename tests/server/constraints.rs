//! What the schema enforces on its own, whatever a handler does.

use server_axum::db::{Db, Insert, insert};
use server_axum::util::clock::Timestamp;
use server_axum::util::ids::ulid;
use server_axum::util::version::normalize_version;

use crate::support::database::{TestDatabase, every_database};

fn now() -> Timestamp {
    Timestamp::parse("2026-01-01T00:00:00Z").unwrap()
}

fn stamped(row: Insert) -> Insert {
    row.set("created_at", now()).set("updated_at", now())
}

async fn accepts(db: &Db, row: Insert) {
    db.execute(row).await.expect("the row is allowed");
}

async fn refuses(db: &Db, row: Insert) {
    assert!(db.execute(row).await.is_err(), "the row is not allowed");
}

fn profile(account: &str, handle: &str) -> Insert {
    stamped(insert("account_profiles").set("account_id", account).set("handle", handle).set("display_name", handle))
}

async fn account(db: &Db, kind: &str, handle: &str) -> String {
    let id = ulid();
    accepts(db, stamped(insert("accounts").set("id", id.as_str()).set("type", kind))).await;
    accepts(db, profile(&id, handle)).await;
    id
}

fn product_row(id: &str, org: &str, slug: &str) -> Insert {
    let row = insert("products").set("id", id).set("slug", slug).set("owner_org_id", org).set("name", slug);
    stamped(row.set("summary", "A product.").set("kind", "bukkit_plugin").set("visibility", "public"))
}

fn version_row(id: &str, product: &str, version: &str, channel: &str, is_latest: bool) -> Insert {
    let row = insert("product_versions").set("id", id).set("product_id", product).set("version", version);
    let row = row.set("version_norm", normalize_version(version)).set("channel", channel).set("is_latest", is_latest);
    row.set("published_at", now()).set("created_at", now())
}

every_database! {
    async fn a_handle_is_lower_case_and_one_of_a_kind(t: TestDatabase) {
        account(&t.db, "user", "alice").await;
        // MySQL and MariaDB compare without case, so there the check of the column holds
        // nothing back and only the validation of a handle does.
        let has_cases = matches!(t.provider, DatabaseProvider::Sqlite | DatabaseProvider::Postgresql);
        for handle in if has_cases { vec!["alice", "Bob"] } else { vec!["alice"] } {
            let id = ulid();
            accepts(&t.db, stamped(insert("accounts").set("id", id.as_str()).set("type", "user"))).await;
            refuses(&t.db, profile(&id, handle)).await;
        }
        refuses(&t.db, stamped(insert("accounts").set("id", ulid()).set("type", "robot"))).await;
    }

    async fn an_address_has_one_account_and_an_account_one_primary_address(t: TestDatabase) {
        let (one, two) = (account(&t.db, "user", "one").await, account(&t.db, "user", "two").await);
        let email = |account: &str, address: &str, is_primary: bool| {
            let row = insert("account_emails").set("id", ulid()).set("account_id", account).set("email", address);
            stamped(row.set("is_primary", is_primary))
        };
        accepts(&t.db, email(&one, "a@example.com", true)).await;
        accepts(&t.db, email(&one, "b@example.com", false)).await;
        accepts(&t.db, email(&one, "c@example.com", false)).await;
        refuses(&t.db, email(&two, "a@example.com", false)).await;
        refuses(&t.db, email(&one, "d@example.com", true)).await;
    }

    async fn an_organization_has_one_owner_and_nobody_twice(t: TestDatabase) {
        let org = account(&t.db, "org", "acme").await;
        let (one, two) = (account(&t.db, "user", "one").await, account(&t.db, "user", "two").await);
        let member = |user: &str, role: &str| {
            stamped(insert("org_members").set("org_id", org.as_str()).set("user_id", user).set("role", role))
        };
        accepts(&t.db, member(&one, "owner")).await;
        refuses(&t.db, member(&one, "admin")).await;
        refuses(&t.db, member(&two, "owner")).await;
        accepts(&t.db, member(&two, "admin")).await;
    }

    async fn a_version_is_unique_and_has_one_sensible_file(t: TestDatabase) {
        let org = account(&t.db, "org", "acme").await;
        if t.enforces_references() {
            refuses(&t.db, product_row(&ulid(), &ulid(), "orphan")).await;
        }
        let (product, version) = (ulid(), ulid());
        accepts(&t.db, product_row(&product, &org, "tool")).await;
        accepts(&t.db, version_row(&version, &product, "1.0.0", "release", false)).await;
        refuses(&t.db, version_row(&ulid(), &product, "1.0.0", "release", false)).await;
        let other = ulid();
        accepts(&t.db, product_row(&other, &org, "other")).await;
        accepts(&t.db, version_row(&ulid(), &other, "1.0.0", "release", false)).await;

        let file = |name: &str, size: i64| {
            let row = insert("product_files").set("version_id", version.as_str()).set("file_name", name);
            let row = row.set("storage_key", ulid()).set("size_bytes", size).set("sha256", "a".repeat(64));
            row.set("content_type", "application/java-archive").set("upload_source", "web").set("created_at", now())
        };
        refuses(&t.db, file("../../etc/cron.d/payload", 1024)).await;
        refuses(&t.db, file("empty.jar", 0)).await;
        accepts(&t.db, file("one.jar", 1024)).await;
        refuses(&t.db, file("two.jar", 1024)).await;
    }

    async fn a_channel_has_one_latest_version(t: TestDatabase) {
        let org = account(&t.db, "org", "acme").await;
        let product = ulid();
        accepts(&t.db, product_row(&product, &org, "tool")).await;
        let latest = |version: &str, channel: &str| version_row(&ulid(), &product, version, channel, true);
        accepts(&t.db, latest("1.0.0", "release")).await;
        accepts(&t.db, latest("1.1.0-beta", "beta")).await;
        refuses(&t.db, latest("1.0.1", "release")).await;
    }

    async fn a_plugin_is_on_a_server_once(t: TestDatabase) {
        let owner = account(&t.db, "user", "operator").await;
        let (alpha, beta) = (ulid(), ulid());
        for id in [&alpha, &beta] {
            let row = insert("minecraft_servers").set("id", id.as_str()).set("owner_account_id", owner.as_str());
            let row = row.set("server_key", ulid()).set("name", "a server").set("platform", "paper");
            accepts(&t.db, stamped(row.set("mc_version", "26.4").set("agent_version", "1.0.0"))).await;
        }
        let installed = |server: &str| {
            let row = insert("server_plugins").set("server_id", server).set("plugin_id", "Essentials");
            stamped(row.set("installed_version", "2.19.0").set("state", "installed"))
        };
        accepts(&t.db, installed(&alpha)).await;
        accepts(&t.db, installed(&beta)).await;
        refuses(&t.db, installed(&alpha)).await;
    }

    async fn storage_in_use_is_never_negative(t: TestDatabase) {
        let org = account(&t.db, "org", "acme").await;
        let settings = |used: i64| {
            let row = insert("org_settings").set("org_id", org.as_str()).set("membership_tier", "free");
            let row = row.set("storage_quota_bytes", 1000).set("storage_used_bytes", used);
            stamped(row.set("max_file_bytes", 100))
        };
        refuses(&t.db, settings(-1)).await;
        accepts(&t.db, settings(0)).await;
    }
}
