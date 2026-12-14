---
name: add-central-plugin-family
description: Adds central storage routes for an MCEngine-family plugin under src/modules/central behind MCCENTRAL_SERVER_API_KEY. Use when another plugin needs central storage.
metadata:
  tags: agents/skill area/api
  related: "app-structure add-migration api-contract-rules"
  updated: "2026-12-14"
---

# Add a Central Plugin Family

Outcome: A plugin family served at the plugin's own paths, guarded by the shared secret.

## When to Use

- A plugin adds `database.type: central` support.

## Steps

1. **Take the plugin's paths.** Read the plugin's central client to get the exact prefix and
   payloads it already calls. The paths are the plugin's, not this service's.
2. **Add the tables.** Follow [Add a Database Migration](../add-migration/SKILL.md),
   naming the migration `{NNN}-central-{plugin}` and prefixing the plugin's tables with its
   name.
3. **Create the folder.** Add `src/modules/central/{plugin}/` with `repository.ts`
   (`createCentral{Name}Repository(db)`), `routes.ts`
   (`createCentral{Name}Router(repository, clock)`) and an `index.ts` re-exporting both.
   `src/modules/central/mcstory/` is a complete example.
4. **Reuse the shared pieces.** Parse UUIDs and integers with `uuidSchema`, `uuidParam`,
   `integerSchema` and `intParam` from `src/modules/central/http.ts`, and stamp times from
   the clock. A plugin that shares the account and page tables builds on
   `src/modules/central/universe/`, as `mcmultiverse/` and `mcrealm/` do.
5. **Register it.** In `src/modules/central/index.ts`, add the repository to
   `CentralServices`, build it in `createCentralServices`, and mount it in `mountCentral`
   with `app.use('/{prefix}', guard, ...)`. If the plugin sends large bodies, add its prefix
   to the 8 MB JSON parser in `src/app.ts`.
6. **Test it.** Add `test/central-{plugin}.test.ts` using `buildCentral` from
   `test/central-helpers.ts`, including a request without the secret.
7. **Document it.** Add a section for the plugin to `wiki/information/central-api.md` and its
   tables to `wiki/information/data-model.md` in the same commit.

## Verification

- `npm run check` passes ([Run the Checks](../run-the-checks/SKILL.md)).

## Related

- [[app-structure]]
- [Add a Database Migration](../add-migration/SKILL.md)
- [[api-contract-rules]]
