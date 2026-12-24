---
name: Testing Rules
description: How the tests of server-axum start a server and a database, how they run on all four providers, and which guards run with them.
tags:
  - agents/domain
  - area/testing
related:
  - "[Run the Checks](../skills/run-the-checks/SKILL.md)"
  - "[[0005-gitignore-anchoring]]"
  - "[[0006-writable-paths]]"
source-paths:
  - tests/server/
updated: 2026-12-24
---

# Testing Rules

A task is verified when formatting, clippy and every test pass with the three database addresses set: [Run the Checks](../skills/run-the-checks/SKILL.md).

* **Pure logic is tested beside the code**, in `mod tests` of its file.
* **Everything with a route or a table is tested in `tests/server/`**, one file per module, through `TestServer` in `support/server.rs`. It calls the router in its own process, so nothing needs a free port.
* **`every_database!` runs a test on each provider.** SQLite is always there. PostgreSQL, MySQL and MariaDB run when `TEST_POSTGRES_URL`, `TEST_MYSQL_URL` and `TEST_MARIADB_URL` name a server that may create databases, and pass without doing anything when not. Each test has its own database, which is dropped after it.
* **No test changes the environment.** A configuration is made from a literal list.
* **The clock stands still** until a test moves it.
* **A schema rule has a case in `tests/server/constraints.rs`.**
* **A security fix ships with a test that fails without it.**

## Guards

* Nothing under `src/` or `tests/` may be git-ignored, and every path the image writes to is on its volume: `tests/server/repository.rs`. See [[0005-gitignore-anchoring]] and [[0006-writable-paths]].
* Another implementation has to agree with this one: signatures, passwords, tokens and `ETag`s are checked against values that Node made.
