---
name: add-migration
description: Adds a table, column or constraint through a new SQL migration that runs on all four providers. Use when the schema changes.
metadata:
  tags: agents/skill area/database
  related: "persistence-rules testing-rules"
  updated: "2026-12-24"
---

# Add a Database Migration

Outcome: A registered migration with constraint tests.

## When to Use

- A table, column or constraint must be added.

## Steps

1. **Create the file.** Add `src/db/migrations/{NNN}-{name}.sql` with the next number. Never edit a migration that has already shipped. A rule the schema can carry (unique index, `check`) belongs in it.
2. **Use the placeholders.** `{id}`, `{timestamp}`, `{boolean}`, `{bigint}`, `{text}`, `{long_text}`, `{json}` and `{serial_key}` become the type of the provider. Write booleans as `true` or `false`. A statement for some providers only follows a line `-- only: mysql mariadb`.
3. **Register it.** Append it to the list in `src/db/migrator.rs`.
4. **Test it.** Add a case per rule to `tests/server/constraints.rs`, and one to `tests/server/database.rs` when the migration moves rows.
5. **Document it.** Update `wiki/information/data-model.md` in the same commit.

## Verification

- `cargo test` passes with `TEST_POSTGRES_URL`, `TEST_MYSQL_URL` and `TEST_MARIADB_URL` set.
