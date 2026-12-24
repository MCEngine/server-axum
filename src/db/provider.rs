//! What differs between the four SQL engines, in one place.

use crate::config::DatabaseProvider;

/// The words a migration file leaves open, as this provider spells them.
///
/// MySQL cannot index a `text` column without a prefix length, so anything that might
/// be indexed is a `varchar` and anything long is `{text}`. `{long_text}` holds more
/// than the 64 KB a MySQL `text` does.
fn words(provider: DatabaseProvider) -> [(&'static str, &'static str); 8] {
    let [id, timestamp, boolean, bigint, text, long_text, json, serial_key] = match provider {
        DatabaseProvider::Sqlite => {
            ["text", "text", "integer", "integer", "text", "text", "text", "integer primary key autoincrement"]
        }
        DatabaseProvider::Postgresql => {
            ["char(26)", "timestamptz", "boolean", "bigint", "text", "text", "jsonb", "serial primary key"]
        }
        DatabaseProvider::Mysql | DatabaseProvider::Mariadb => [
            "char(26)",
            "datetime(3)",
            "tinyint(1)",
            "bigint",
            "text",
            "mediumtext",
            "json",
            "integer primary key auto_increment",
        ],
    };
    [
        ("{id}", id),
        ("{timestamp}", timestamp),
        ("{boolean}", boolean),
        ("{bigint}", bigint),
        ("{text}", text),
        ("{long_text}", long_text),
        ("{json}", json),
        ("{serial_key}", serial_key),
    ]
}

/// The statements of a migration file for one provider.
///
/// Statements end with `;` at the end of a line. One that starts with the comment
/// `-- only: mysql mariadb` is left out for every provider it does not name.
pub fn render_migration(file: &str, provider: DatabaseProvider) -> Vec<String> {
    let mut file = file.to_owned();
    for (word, spelling) in words(provider) {
        file = file.replace(word, spelling);
    }
    if matches!(provider, DatabaseProvider::Mysql | DatabaseProvider::Mariadb) {
        file = file.replace('"', "`");
    }
    file.split(";\n")
        .map(str::trim)
        .filter(|statement| !statement.is_empty())
        .filter_map(|statement| match statement.strip_prefix("-- only: ") {
            None => Some(statement.to_owned()),
            Some(limited) => {
                let (providers, statement) = limited.split_once('\n')?;
                providers.split(' ').any(|name| name == provider.name()).then(|| statement.to_owned())
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "create table \"a\" (\n  \"id\" {id}\n);\n\n-- only: mysql mariadb\nalter table a;\n";

    #[test]
    fn spells_a_file_for_each_provider() {
        assert_eq!(render_migration(FILE, DatabaseProvider::Sqlite), ["create table \"a\" (\n  \"id\" text\n)"]);
        assert_eq!(
            render_migration(FILE, DatabaseProvider::Mariadb),
            ["create table `a` (\n  `id` char(26)\n)", "alter table a"]
        );
    }
}
