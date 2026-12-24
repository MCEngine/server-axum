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

1. **Create the module.** Add `src/modules/{name}/` with `repository.rs` (free functions that take `&Db`), `service.rs` (`{Name}Service` with `impl FromRef<AppState>`), `routes.rs` and `mod.rs`, which exposes `routes()`. `src/modules/news/` is the smallest complete example.
2. **Validate.** Read bodies and queries with `body.fields()` and `query.fields()`, path parameters with `Params`, and raise only the constructors of `src/error.rs`.
3. **Guard per route.** Take `Session`, `AnyActor` or `MaybeActor` of `src/modules/auth/actor.rs` as an argument, and call `actor.require_scope(...)` where a token needs a scope.
4. **Add the schema** when the module owns tables: a new file under `src/db/migrations/`, listed in `src/db/migrator.rs`.
5. **Mount it.** Add it to `src/modules/mod.rs` and merge its `routes()` in `src/app.rs`.
6. **Test it.** Add `tests/server/{name}.rs`, list it in `tests/server/main.rs`, and use `TestServer` and `every_database!`.
7. **Document it.** Add the routes to `wiki/information/api-contract.md` in the same commit: clients compile against that page. If a skill in `skills/` shows a route you changed, change it too.

## Verification

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
