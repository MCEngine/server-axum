---
name: run-the-checks
description: Formats, lints, tests and audits server-axum with cargo, on all four databases. Use before every commit that changes code, tests or dependencies.
metadata:
  tags: agents/skill area/testing
  related: "testing-rules repository-map"
  updated: "2026-12-24"
---

# Run the Checks

Outcome: formatting, clippy, every test on every database, and the audit pass.

## When to Use

- Before committing a change to `src/`, `tests/`, `Cargo.toml` or `Cargo.lock`.

## Prerequisites

- The newest stable Rust (`rustup update stable`) and `cargo install cargo-audit --locked`.
- PostgreSQL, MySQL 8 and MariaDB servers with a user that may create databases.

## Steps

1. Name the servers. Without a variable the tests of that provider do nothing.
   ```bash
   export TEST_POSTGRES_URL=postgres://postgres@127.0.0.1:5432/postgres
   export TEST_MYSQL_URL=mysql://test:test@127.0.0.1:3306/mysql
   export TEST_MARIADB_URL=mysql://test:test@127.0.0.1:3307/mysql
   ```
2. Format and lint.
   ```bash
   cargo fmt
   cargo clippy --all-targets -- -D warnings
   ```
3. Test. One module on its own is `cargo test --test server news::`.
   ```bash
   cargo test
   ```
4. Audit, after a change of dependencies.
   ```bash
   cargo audit
   ```

## Verification

- Every command exits with code 0, and `cargo audit` prints no warning.
