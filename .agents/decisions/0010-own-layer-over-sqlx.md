---
name: 0010 Own Layer Over sqlx Decision
description: Why the persistence layer is a thin layer of its own over sqlx instead of an ORM or the Any driver.
tags:
  - agents/decision
date: 2026-12-24
status: accepted
---

# Own layer over sqlx

## Context

About 200 statements have to run on four providers, with the provider chosen at startup, on a schema that already exists.

## Options

- **SeaORM or Diesel:** entities for about 60 tables, a migration table of their own, and still raw SQL for the upserts.
- **`sqlx::Any`:** knows neither times nor JSON nor the different placeholders, and loses the type of a column.
- **One pool per provider behind a small layer:** the statements are written once, and what differs is in one file per provider.

## Decision

The third. `src/db/` turns `?` into the placeholder of the provider, writes upserts, reads a row into a struct through serde, and evens out booleans, times, JSON, big numbers and row counts. Migrations are SQL files with placeholders for column types. The lock and the bookkeeping tables are those of Kysely.

## Consequences

- Statements are checked by tests on each provider, not by the compiler.
- It replaces [[0001-query-builder-over-orm]]; its reasons against an ORM still hold.
