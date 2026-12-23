---
name: Persistence Rules
description: Rules for the Kysely persistence layer in src/db of server-expressjs, covering schema constraints, migrations and the four SQL providers.
tags:
  - agents/domain
  - area/database
related:
  - "[Add a Database Migration](../skills/add-migration/SKILL.md)"
  - "[[0001-query-builder-over-orm]]"
source-paths:
  - src/db/
updated: 2026-12-23
---

# Persistence Rules

Rules for the Kysely layer in `src/db/`. The table reference is `wiki/information/data-model.md`.

The persistence layer is Kysely with hand-written migrations over SQLite, PostgreSQL, MySQL
and MariaDB. Why not Prisma:
[[0001-query-builder-over-orm]].
The table reference is `wiki/information/data-model.md`.

## Rules

* **A rule the schema can carry, the schema carries.** Use partial unique indexes and
  `CHECK` constraints, not handler code. A rule that lives only in a handler is one a later
  refactor routes around without failing a test.
* **`src/db/schema.ts` is hand-written and nothing generates it.** Nothing keeps it in step
  with the migrations. `test/db-constraints.test.ts` has one case per schema rule and is what
  catches drift, but only where it looks.
* **A migration is never edited after it has shipped.** Add a new file under
  `src/db/migrations/` and append it to the literal list in `src/db/migrator.ts`, so adding
  one is a visible diff.
* **Nothing outside `src/db/` knows which provider is running.** Dialect differences live in
  `src/db/types.ts` and the plugins in `src/db/plugins.ts`. A repository that branches on the
  provider has put the knowledge in the wrong place.
* **Write a boolean as `true` or `false` in a migration, never `1` or `0`.** PostgreSQL refuses
  the number; the other three accept both. `test/postgresql.test.ts` checks the statements.
* **`pg` reads `bigint` and JSON through `postgresParser`** in `src/db/dialect.ts`, so they reach
  a repository as a number and as text, as SQLite gives them.
* **Each driver is imported only inside its own branch** of `src/db/dialect.ts`
  (`better-sqlite3`, `pg`, `mysql2`).
* **New auto-numbered rows go through `insertSerial`** in `src/db/serial.ts`, which uses
  `RETURNING` or the insert id, whichever the engine has.

## SQLite gotchas

* Its driver refuses to bind a boolean and it has no boolean type, so `src/db/plugins.ts`
  rewrites booleans to integers going in and back on the way out.
* `PRAGMA foreign_keys` is off by default. `dialect.ts` turns it on. Without it every foreign
  key is decorative and the constraint suite would pass against a database enforcing nothing.
