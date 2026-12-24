---
name: add-api-module
description: Adds a domain module under src/modules with its routes mounted under /api/v1. Use when a new API area is needed.
metadata:
  tags: agents/skill area/api
  related: "app-structure api-contract-rules add-migration"
  updated: "2026-12-24"
---

# Add an API Module

Outcome: A new module with repository, service, routes, tests and a contract entry.

## When to Use

- A new `/api/v1` area is needed.

## Steps

1. **Create the module.** Add `src/modules/{name}/` with `repository.ts`
   (`create{Name}Repository(db)`), `service.ts` (`create{Name}Service(repository, clock)`),
   `routes.ts` (`create{Name}Router(service, ...)`, returning an Express `Router`) and an
   `index.ts` that re-exports the three factories and their types. `src/modules/news/` is
   the smallest complete example.
2. **Validate and fail with `ApiError`.** Parse bodies and queries with Zod in the router,
   read path parameters through `pathParam` in `src/http/params.ts`, and raise only the
   constructors in `src/errors.ts`.
3. **Guard per route.** Use `requireSession`, `requireActor` or `requireScope` from
   `src/modules/auth/middleware.ts` on each route that needs one; the actor is already
   attached for every `/api/v1` route.
4. **Add the schema.** If the module owns tables, migrate:
   Add `src/db/migrations/{NNN}-{name}.ts` with the next number, taking column types from its `DialectTypes` argument, append it to the list in `migrations()` in `src/db/migrator.ts`, type the table in `src/db/schema.ts`, add a case per rule to `test/db-constraints.test.ts` and update `wiki/information/data-model.md`. Never edit a shipped migration.
5. **Wire it into the app.** Add an optional field to `AppServices` in `src/app.ts` and mount
   the router with `app.use('/api/v1', ...)` inside an `if (services.{name} !== undefined)`
   block, before `notFoundHandler`.
6. **Build it at startup.** Construct the service in `src/index.ts` and add it to the
   `services` object passed to `createApp`.
7. **Test it.** Add `test/{name}.test.ts`, building the app in-process (see
   `buildStack` in `test/auth-helpers.ts`) and driving it with Supertest.
   Never mutate `process.env` in a test; the test database is a real file, not `:memory:`.
8. **Document it.** Add the routes to `wiki/information/api-contract.md` in the same commit: clients compile against that page.
   If a skill in `skills/` shows a route you changed, change it too.

## Verification

- `npm run check` (type check, then the Vitest suite) exits 0. It needs Node 22 and `npm ci`.
