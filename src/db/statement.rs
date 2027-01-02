//! Statements: SQL text with bound values, and builders for inserts and updates.
//!
//! The SQL is written once for all four providers. Placeholders are `?`, identifiers
//! are never quoted, and what differs between providers is spelled here.

use crate::config::DatabaseProvider;
use crate::db::value::Value;

/// Something a database can run.
pub trait Statement {
    /// The text for one provider, with `?` placeholders, and its values in order.
    fn render(self, provider: DatabaseProvider) -> Sql;
}

/// SQL text and the values of its `?` placeholders.
///
/// Values are always bound, never written into the text. A `?` inside a quoted
/// literal is not supported.
#[derive(Clone, Debug, Default)]
pub struct Sql {
    pub(super) text: String,
    pub(super) values: Vec<Value>,
}

/// Starts a statement: `sql("select id from news where id = ?").bind(id)`.
pub fn sql(text: impl Into<String>) -> Sql {
    Sql { text: text.into(), values: Vec::new() }
}

impl Sql {
    pub fn bind(mut self, value: impl Into<Value>) -> Self {
        self.values.push(value.into());
        self
    }

    /// Adds more text, for a condition that is not always there.
    pub fn push(mut self, text: &str) -> Self {
        self.text.push_str(text);
        self
    }

    /// Adds `text` and binds the value, when there is one.
    pub fn push_some(self, text: &str, value: Option<impl Into<Value>>) -> Self {
        match value {
            Some(value) => self.push(text).bind(value),
            None => self,
        }
    }

    /// Adds `(?, ?, ?)` with one placeholder per value. An empty list matches nothing.
    pub fn push_list<V: Into<Value>>(mut self, values: impl IntoIterator<Item = V>) -> Self {
        let before = self.values.len();
        self.values.extend(values.into_iter().map(Into::into));
        let count = self.values.len() - before;
        self.text.push_str(&if count == 0 { "(null)".into() } else { format!("({})", placeholders(count)) });
        self
    }

    fn append(mut self, other: Self) -> Self {
        self.text.push_str(&other.text);
        self.values.extend(other.values);
        self
    }
}

impl Statement for Sql {
    fn render(self, _provider: DatabaseProvider) -> Sql {
        self
    }
}

fn placeholders(count: usize) -> String {
    vec!["?"; count].join(", ")
}

/// Inserts one row: `insert("news").set("id", id).set("title", title)`.
#[must_use]
pub struct Insert {
    table: &'static str,
    columns: Vec<&'static str>,
    values: Vec<Value>,
    conflict: Option<Conflict>,
}

struct Conflict {
    key: &'static [&'static str],
    update: Vec<(&'static str, Merge)>,
}

/// What becomes of a column when the row is there already.
#[derive(Clone, Copy)]
pub enum Merge {
    Replace,
    Add,
    Least,
    Greatest,
}

pub fn insert(table: &'static str) -> Insert {
    Insert { table, columns: Vec::new(), values: Vec::new(), conflict: None }
}

impl Insert {
    pub fn set(mut self, column: &'static str, value: impl Into<Value>) -> Self {
        self.columns.push(column);
        self.values.push(value.into());
        self
    }

    /// Changes these columns of the row that already has this unique key.
    pub fn or_update(self, key: &'static [&'static str], columns: &[&'static str]) -> Self {
        self.or_merge(key, columns.iter().map(|column| (*column, Merge::Replace)).collect())
    }

    /// Joins these columns with those of the row that already has this unique key, such as a sum.
    pub fn or_merge(mut self, key: &'static [&'static str], columns: Vec<(&'static str, Merge)>) -> Self {
        self.conflict = Some(Conflict { key, update: columns });
        self
    }

    /// Leaves the row that already has this unique key alone.
    ///
    /// The number of affected rows does not say whether a row was inserted: MySQL counts
    /// the row it found.
    pub fn or_ignore(mut self, key: &'static [&'static str]) -> Self {
        self.conflict = Some(Conflict { key, update: Vec::new() });
        self
    }
}

impl Statement for Insert {
    fn render(self, provider: DatabaseProvider) -> Sql {
        let mut text = format!(
            "insert into {} ({}) values ({})",
            self.table,
            self.columns.join(", "),
            placeholders(self.columns.len())
        );
        if let Some(conflict) = &self.conflict {
            text.push_str(&conflict.render(self.table, provider));
        }
        Sql { text, values: self.values }
    }
}

impl Conflict {
    fn render(&self, table: &str, provider: DatabaseProvider) -> String {
        let is_mysql = matches!(provider, DatabaseProvider::Mysql | DatabaseProvider::Mariadb);
        let key = self.key.join(", ");
        if self.update.is_empty() {
            return if is_mysql {
                // Setting a column to itself, because `insert ignore` would also hide other errors.
                format!(" on duplicate key update {0} = {0}", self.key[0])
            } else {
                format!(" on conflict ({key}) do nothing")
            };
        }
        let (least, greatest) =
            if provider == DatabaseProvider::Sqlite { ("min", "max") } else { ("least", "greatest") };
        let assignments = self.update.iter().map(|(column, merge)| {
            let new = if is_mysql { format!("values({column})") } else { format!("excluded.{column}") };
            let value = match merge {
                Merge::Replace => new,
                Merge::Add => format!("{table}.{column} + {new}"),
                Merge::Least => format!("{least}({table}.{column}, {new})"),
                Merge::Greatest => format!("{greatest}({table}.{column}, {new})"),
            };
            format!("{column} = {value}")
        });
        let assignments = assignments.collect::<Vec<_>>().join(", ");
        if is_mysql {
            format!(" on duplicate key update {assignments}")
        } else {
            format!(" on conflict ({key}) do update set {assignments}")
        }
    }
}

/// Changes rows: `update("news", sql("id = ?").bind(id)).set("title", title)`.
#[must_use]
pub struct Update {
    table: &'static str,
    condition: Sql,
    assignments: Vec<Sql>,
}

pub fn update(table: &'static str, condition: Sql) -> Update {
    Update { table, condition, assignments: Vec::new() }
}

impl Update {
    pub fn set(self, column: &'static str, value: impl Into<Value>) -> Self {
        self.set_to(column, sql("?").bind(value))
    }

    /// Sets a column when there is a value, for a patch that leaves the rest alone.
    pub fn set_some(self, column: &'static str, value: Option<impl Into<Value>>) -> Self {
        match value {
            Some(value) => self.set(column, value),
            None => self,
        }
    }

    /// Sets a column to an expression: `.set_to("amount", sql("amount + ?").bind(5))`.
    pub fn set_to(mut self, column: &'static str, expression: Sql) -> Self {
        self.assignments.push(sql(format!("{column} = ")).append(expression));
        self
    }
}

impl Statement for Update {
    /// The assignments come first, so their values are bound before those of the condition.
    fn render(self, _provider: DatabaseProvider) -> Sql {
        let mut statement = sql(format!("update {} set ", self.table));
        for (index, assignment) in self.assignments.into_iter().enumerate() {
            statement = statement.push(if index == 0 { "" } else { ", " }).append(assignment);
        }
        statement.push(" where ").append(self.condition)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(statement: impl Statement, provider: DatabaseProvider) -> String {
        statement.render(provider).text
    }

    #[test]
    fn builds_a_condition_that_is_not_always_there() {
        let statement = sql("select id from news where 1 = 1")
            .push_some(" and id < ?", Some("x"))
            .push_some(" and title = ?", None::<&str>)
            .push(" and id in ")
            .push_list(["a", "b"]);
        assert_eq!(statement.text, "select id from news where 1 = 1 and id < ? and id in (?, ?)");
        assert_eq!(statement.values, ["x", "a", "b"].map(Value::from));
        assert_eq!(sql("id in ").push_list(Vec::<String>::new()).text, "id in (null)");
    }

    #[test]
    fn spells_an_upsert_for_each_provider() {
        let upsert = || insert("t").set("k", 1).set("a", "x").or_update(&["k"], &["a"]);
        let ignore = || insert("t").set("k", 1).or_ignore(&["k"]);
        for provider in [DatabaseProvider::Sqlite, DatabaseProvider::Postgresql] {
            assert_eq!(
                text(upsert(), provider),
                "insert into t (k, a) values (?, ?) on conflict (k) do update set a = excluded.a"
            );
            assert_eq!(text(ignore(), provider), "insert into t (k) values (?) on conflict (k) do nothing");
        }
        for provider in [DatabaseProvider::Mysql, DatabaseProvider::Mariadb] {
            assert_eq!(
                text(upsert(), provider),
                "insert into t (k, a) values (?, ?) on duplicate key update a = values(a)"
            );
            assert_eq!(text(ignore(), provider), "insert into t (k) values (?) on duplicate key update k = k");
        }
    }

    #[test]
    fn joins_a_row_with_the_one_that_is_there() {
        let merged = || {
            insert("t")
                .set("k", 1)
                .set("n", 2)
                .set("at", 3)
                .or_merge(&["k"], vec![("n", Merge::Add), ("at", Merge::Least)])
        };
        let start = "insert into t (k, n, at) values (?, ?, ?)";
        assert_eq!(
            text(merged(), DatabaseProvider::Sqlite),
            format!("{start} on conflict (k) do update set n = t.n + excluded.n, at = min(t.at, excluded.at)")
        );
        assert_eq!(
            text(merged(), DatabaseProvider::Postgresql),
            format!("{start} on conflict (k) do update set n = t.n + excluded.n, at = least(t.at, excluded.at)")
        );
        assert_eq!(
            text(merged(), DatabaseProvider::Mysql),
            format!("{start} on duplicate key update n = t.n + values(n), at = least(t.at, values(at))")
        );
    }

    #[test]
    fn binds_assignments_before_the_condition() {
        let statement = update("t", sql("k = ?").bind("key"))
            .set("a", "x")
            .set_some("b", None::<&str>)
            .set_to("n", sql("n + ?").bind(5))
            .render(DatabaseProvider::Sqlite);
        assert_eq!(statement.text, "update t set a = ?, n = n + ? where k = ?");
        assert_eq!(statement.values, [Value::from("x"), Value::from(5), Value::from("key")]);
    }
}
