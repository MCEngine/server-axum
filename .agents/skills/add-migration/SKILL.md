---
name: add-migration
description: Adds a table, column or constraint through a new Kysely migration that runs on all four SQL providers. Use when the schema changes.
metadata:
  tags: agents/skill area/database
  related: "persistence-rules testing-rules"
  updated: "2026-12-24"
---

# Add a Database Migration

Outcome: A registered migration with typed schema and constraint tests.

## When to Use

- A table, column or constraint must be added.

## Steps

1. **Create the file.** Add `src/db/migrations/{NNN}-{name}.ts` with the next number,
   exporting `migration{NNN}{Name}(t: DialectTypes): Migration` as the existing files do.
   Never edit a migration that has already shipped.
   A rule the schema can carry (partial unique index, `CHECK`) belongs in the schema. Write booleans as
   `true` or `false`, never `1` or `0`.
2. **Use the dialect types.** Take column types from `t` (`t.id`, `t.timestamp`, `t.text`,
   `t.json`, `t.serial` and the rest in `src/db/types.ts`) through `sql.raw(...)`, and guard
   partial indexes with `t.supportsPartialIndex`. Never branch on the provider in the file.
3. **Register it.** Import it in `src/db/migrator.ts` and append it to the literal list
   returned by `migrations()`.
4. **Type it.** Add each new table interface to `src/db/schema.ts` and its key to the
   `Database` interface. Nothing generates this file.
5. **Test it.** Add one case per schema rule to `test/db-constraints.test.ts`, and a
   `describe('{NNN}-{name}')` block in `test/migrator.test.ts` when the migration moves
   existing rows. Never mutate `process.env`; the test database is a real file, not `:memory:`.
6. **Document it.** Update `wiki/information/data-model.md` in the same commit.

## Verification

- `npm run check` (type check, then the Vitest suite) exits 0. It needs Node 22 and `npm ci`.
