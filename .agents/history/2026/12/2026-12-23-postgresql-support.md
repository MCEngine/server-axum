---
name: 2026-12-23 PostgreSQL Support Task Record
description: A new PostgreSQL database migrates, and bigint and JSON columns read as the repositories expect, with one entry per task.
tags:
  - agents/history
  - area/database
date: 2026-12-23
---

# Task: make the server run on PostgreSQL

## Why

A new PostgreSQL database failed at migration `001-initial`. With that fixed, running the test
suite on PostgreSQL showed two more faults that had been hidden behind it.

## Tasks

| # | Title | Branch |
|---|---|---|
| 1 | Fix the migration and the values read from PostgreSQL | `fix/postgresql-boolean-default` |
| 2 | Release 0.8.2 | `release/0.8.2` |

### Task 1: fix/postgresql-boolean-default

- `src/db/migrations/001-initial.ts`: boolean defaults and the two partial indexes use `false` and `true`. The migration was edited although it had shipped, because it never finished on PostgreSQL and a later migration could not run before it. The schema on SQLite, MySQL and MariaDB means the same.
- `src/db/dialect.ts`: `postgresParser` reads `bigint` as a number and `jsonb` as text. Before, sizes, quotas and wallet amounts arrived as strings, and the audit trail answered 500.
- Verified: `npm run check` (424 tests) and `npm run build`. On PostgreSQL 16, the server started on an empty database, all migrations ran up and down, and the 422 older tests ran against it with a temporary helper: 418 passed. The other 4 are migration tests written for SQLite's catalogue or column types.
- Left: the suite still runs on SQLite only. MySQL and MariaDB were not run, see [[known-issues#^mysql-json-parsed]].

### Task 2: release/0.8.2

- `version` in `package.json` and `package-lock.json` from `0.8.1` to `0.8.2`, and the changelog in `wiki/logs/0/8/2/`.
