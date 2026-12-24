---
name: add-central-plugin-family
description: Adds central storage routes for an MCEngine-family plugin under src/modules/central behind MCCENTRAL_SERVER_API_KEY. Use when another plugin needs central storage.
metadata:
  tags: agents/skill area/api
  related: "app-structure add-migration api-contract-rules"
  updated: "2026-12-24"
---

# Add a Central Plugin Family

Outcome: A plugin family served at the plugin's own paths, guarded by a scope of its own.

## When to Use

- A plugin adds `database.type: central` support.

## Steps

1. **Take the plugin's paths.** Read the central client of the plugin to get the exact prefix and payloads it already calls. The paths are the plugin's, not this server's.
2. **Add the tables** in `src/db/migrations/{NNN}-central-{plugin}.sql`, prefixed with the name of the plugin, and list the file in `src/db/migrator.rs`. Never edit a shipped migration.
3. **Create the folder** `src/modules/central/{plugin}/` with `repository.rs`, `routes.rs` and `mod.rs`, which exposes `routes()`.
4. **Reuse the shared pieces.** `src/modules/central/http.rs` reads UUIDs, account types and numbers. Times come from `app.now()`. A plugin that shares the account and page tables builds on `src/modules/central/universe/`.
5. **Register it.** Add a `CentralScope` in `src/modules/central/keys/scopes.rs`, and the prefix, scope and `routes()` to the list in `src/modules/central/mod.rs`. When the plugin sends large bodies, add its prefix to `LARGE_BODIES` in `src/http/pipeline.rs`.
6. **Test it.** Add `tests/server/central_{plugin}.rs`, list it in `tests/server/main.rs`, and add the prefix to the guard test in `tests/server/central_keys.rs`.
7. **Document it.** Add a section to `wiki/information/central-api.md` and the tables to `wiki/information/data-model.md` in the same commit. Add the family and its scope to the published skills that list them in `skills/`.

## Verification

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
