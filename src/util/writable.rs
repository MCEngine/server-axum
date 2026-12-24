//! The check that every directory the server writes to is writable, before it starts.

use std::fs;
use std::path::{Path, PathBuf, absolute};

use crate::config::{Config, DatabaseProvider};
use crate::util::ids::ulid;

/// The directory of the SQLite file, when the server writes a local database.
pub fn sqlite_directory(config: &Config) -> Option<PathBuf> {
    if config.database_provider != DatabaseProvider::Sqlite || config.sqlite_file() == ":memory:" {
        return None;
    }
    let file = absolute(config.sqlite_file()).ok()?;
    file.parent().map(Path::to_owned)
}

/// Every directory this configuration needs, with what it is for.
pub fn writable_directories(config: &Config) -> Vec<(PathBuf, &'static str)> {
    let mut directories = vec![(config.storage_dir.clone(), "STORAGE_DIR")];
    directories.extend(sqlite_directory(config).map(|dir| (dir, "The directory DATABASE_URL points into")));
    directories
}

/// Creates a missing directory and proves a file can be written to it.
///
/// Without this the first symptom is whatever the database driver says, which names
/// neither the path nor the reason, and the reason is almost always ownership.
pub fn ensure_writable_directory(directory: &Path, what: &str) -> Result<(), String> {
    let probe = directory.join(format!(".writable-{}", ulid()));
    fs::create_dir_all(directory).and_then(|()| fs::write(&probe, [])).and_then(|()| fs::remove_file(&probe)).map_err(
        |reason| {
            format!(
                "{what} is not writable: {}. This service runs as an unprivileged user, so every directory it \
                 writes to must be owned by that user \u{2014} a volume mounted here as root will fail this check even \
                 though the configuration is correct. ({reason})",
                directory.display()
            )
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::test_config;

    #[test]
    fn finds_the_sqlite_directory() {
        let sqlite = test_config(&[("DATABASE_URL", "file:/data/app.sqlite"), ("STORAGE_DIR", "/srv/artifacts")]);
        assert_eq!(sqlite_directory(&sqlite), Some("/data".into()));
        assert_eq!(writable_directories(&sqlite).len(), 2);
    }

    #[test]
    fn has_no_sqlite_directory_when_the_database_is_elsewhere() {
        let postgres =
            test_config(&[("DATABASE_PROVIDER", "postgresql"), ("DATABASE_URL", "postgres://u:p@db:5432/x")]);
        assert_eq!(sqlite_directory(&postgres), None);
        assert_eq!(writable_directories(&postgres).len(), 1);
    }

    #[test]
    fn creates_a_missing_directory_and_leaves_nothing_in_it() {
        let root = tempfile::tempdir().unwrap();
        let nested = root.path().join("a/b/c");
        ensure_writable_directory(&nested, "STORAGE_DIR").unwrap();
        assert_eq!(fs::read_dir(nested).unwrap().count(), 0);
    }

    #[test]
    fn names_the_path_and_the_likely_cause() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("not-a-directory");
        fs::write(&file, []).unwrap();
        let error = ensure_writable_directory(&file.join("sub"), "STORAGE_DIR").unwrap_err();
        assert!(error.starts_with("STORAGE_DIR is not writable: "), "{error}");
        assert!(error.contains("not-a-directory/sub. This service runs as an unprivileged user"), "{error}");
    }
}
