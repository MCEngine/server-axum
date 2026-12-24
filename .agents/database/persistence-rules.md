---
name: Persistence Rules
description: Rules for the sqlx layer in src/db of server-axum, covering statements, rows, migrations and the four SQL providers.
tags:
  - agents/domain
  - area/database
related:
  - "[Add a Database Migration](../skills/add-migration/SKILL.md)"
  - "[[0010-own-layer-over-sqlx]]"
source-paths:
  - src/db/
updated: 2026-12-24
---

# Persistence Rules

One set of statements runs on SQLite, PostgreSQL, MySQL 8 and MariaDB. The table reference is `wiki/information/data-model.md`.

## Rules

* **A rule the schema can carry, the schema carries.** Use unique indexes and `check` constraints, not handler code. `tests/server/constraints.rs` has a case per rule.
* **A migration is never edited after it has shipped.** Add `src/db/migrations/{NNN}-{name}.sql` and append it to the list in `src/db/migrator.rs`.
* **Nothing outside `src/db/` knows which provider runs.** Differences live in `src/db/engine/` and in the placeholders of a migration.
* **Statements are lower-case portable SQL with `?`**, made with `sql`, `insert` and `update` of `crate::db`. Values are bound, never written into the text.
* **Rows are read into structs by column name.** A column named `is_*` or `has_*` is a boolean, JSON columns arrive as JSON text, times as `Timestamp`.
* **`execute` answers how many rows were found**, on every provider.
* **A new auto-numbered row goes through `insert_serial`.**
* **The bookkeeping tables are those of Kysely** (`kysely_migration`, `kysely_migration_lock`), so a database of the TypeScript server opens unchanged. ^kysely-tables

* **The unique key decides who came first.** Use `Db::insert_if_new`, or an upsert that locks the row, and read afterwards. A read before the insert is a race that ends in a 500.
* **No upsert on a table with a second unique key.** MySQL and MariaDB then update the row of the other key.
* **Texts over 64 KB are `{long_text}`**, which is `longtext` on MySQL and MariaDB and `text` elsewhere. See migration 022.
* **Transactions are READ COMMITTED on MySQL and MariaDB**, as on PostgreSQL. With their default, a read after a waiting lock still shows the old rows.

## Traps

* SQLite has one connection. Inside a transaction every call goes to the transaction, or it waits for itself.
* `PRAGMA foreign_keys` is off by default in SQLite; `src/db/engine/sqlite.rs` turns it on.
* MySQL 8 reads a reference in a column definition and ignores it. MariaDB, PostgreSQL and SQLite enforce it.
* MySQL and MariaDB compare texts without case, so `check (handle = lower(handle))` holds nothing back there.
* PostgreSQL uses an index on a `char(26)` column only when the bound value has no type; the engine binds text that way.
