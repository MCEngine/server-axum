//! Every statement about access rules.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use super::decision::AccessRule;
use crate::db::{Db, Error, Insert, Sql, insert, sql, update};
use crate::util::clock::Timestamp;

/// Where the rules of one kind of place are.
pub struct RuleTable {
    pub table: &'static str,
    /// The column with the id of the place, and the table that id is from.
    pub place_column: &'static str,
    pub place_table: &'static str,
}

/// A rule and the place it is about.
#[derive(Debug, Serialize, Deserialize)]
pub struct PlacedRule {
    pub place_id: String,
    #[serde(flatten)]
    pub rule: AccessRule,
}

impl RuleTable {
    /// The rules of every place, for a server that has to decide without waiting.
    pub async fn list_all(&self, db: &Db) -> Result<Vec<PlacedRule>, Error> {
        let Self { table, place_column, .. } = self;
        let columns = format!("{place_column} as place_id, rule, membership_type, account_type, account_uuid");
        db.fetch_all(sql(format!("select {columns} from {table} order by {place_column}, created_at, id"))).await
    }

    pub async fn list(&self, db: &Db, place_id: &str) -> Result<Vec<AccessRule>, Error> {
        let Self { table, place_column, .. } = self;
        let rules = sql(format!("select rule, membership_type, account_type, account_uuid from {table}"))
            .push(&format!(" where {place_column} = ? order by created_at, id"))
            .bind(place_id);
        db.fetch_all(rules).await
    }

    /// Adds a rule. Answers false when the place already has it.
    pub async fn add(&self, db: &Db, place_id: &str, rule: &AccessRule, at: Timestamp) -> Result<bool, Error> {
        let tx = db.begin().await?;
        self.lock_place(&tx, place_id).await?;
        let same = self.matching("select id from", place_id, rule);
        if tx.fetch_optional::<Value>(same).await?.is_some() {
            return Ok(false);
        }
        tx.execute(self.row(Uuid::new_v4().to_string(), place_id, rule, at)).await?;
        tx.commit().await?;
        Ok(true)
    }

    /// Removes a rule. Answers false when the place did not have it.
    pub async fn remove(&self, db: &Db, place_id: &str, rule: &AccessRule) -> Result<bool, Error> {
        Ok(db.execute(self.matching("delete from", place_id, rule)).await? > 0)
    }

    /// Replaces every rule of a place.
    pub async fn replace(&self, db: &Db, place_id: &str, rules: &[AccessRule], at: Timestamp) -> Result<(), Error> {
        let Self { table, place_column, .. } = self;
        // The rules share their time, so ids in order are what keeps them in order.
        let mut ids: Vec<String> = rules.iter().map(|_| Uuid::new_v4().to_string()).collect();
        ids.sort_unstable();

        let tx = db.begin().await?;
        self.lock_place(&tx, place_id).await?;
        tx.execute(sql(format!("delete from {table} where {place_column} = ?")).bind(place_id)).await?;
        for (id, rule) in ids.into_iter().zip(rules) {
            tx.execute(self.row(id, place_id, rule, at)).await?;
        }
        tx.commit().await
    }

    /// Makes a second change of the same rules wait: no unique key covers them.
    async fn lock_place(&self, tx: &Db, place_id: &str) -> Result<(), Error> {
        let lock = update(self.place_table, sql("id = ?").bind(place_id)).set_to("updated_at", sql("updated_at"));
        tx.execute(lock).await.map(drop)
    }

    /// `action` and a condition for the rows of a place that hold this rule.
    fn matching(&self, action: &str, place_id: &str, rule: &AccessRule) -> Sql {
        let Self { table, place_column, .. } = self;
        let rows =
            sql(format!("{action} {table} where {place_column} = ? and rule = ?")).bind(place_id).bind(name(rule));
        match rule {
            AccessRule::Require { membership_type } => rows.push(" and membership_type = ?").bind(membership_type),
            AccessRule::Allow(account) | AccessRule::Deny(account) => rows
                .push(" and account_type = ? and account_uuid = ?")
                .bind(&account.account_type)
                .bind(&account.account_uuid),
        }
    }

    fn row(&self, id: String, place_id: &str, rule: &AccessRule, at: Timestamp) -> Insert {
        let row = insert(self.table)
            .set("id", id)
            .set(self.place_column, place_id)
            .set("rule", name(rule))
            .set("created_at", at);
        match rule {
            AccessRule::Require { membership_type } => row.set("membership_type", membership_type),
            AccessRule::Allow(account) | AccessRule::Deny(account) => {
                row.set("account_type", &account.account_type).set("account_uuid", &account.account_uuid)
            }
        }
    }
}

fn name(rule: &AccessRule) -> &'static str {
    match rule {
        AccessRule::Require { .. } => "require",
        AccessRule::Allow(_) => "allow",
        AccessRule::Deny(_) => "deny",
    }
}
