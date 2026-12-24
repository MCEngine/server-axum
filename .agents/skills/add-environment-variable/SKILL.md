---
name: add-environment-variable
description: Adds a configuration key to the Zod schema in src/config.ts and passes it to the code that needs it. Use when a new setting is required.
metadata:
  tags: agents/skill area/config
  related: "app-structure testing-rules api-contract-rules"
  updated: "2026-12-24"
---

# Add an Environment Variable

Outcome: A validated environment key, documented and tested.

## When to Use

- A new runtime setting is needed.

## Steps

1. **Declare it.** Add the key to the `schema` object in `src/config.ts` with its type,
   bounds and default, and a doc comment saying what it does. A key that is optional when
   blank follows the `MCCENTRAL_SERVER_API_KEY` pattern.
2. **Pass it in.** Read it from the `Config` object in `src/index.ts` (when building a
   service) or in `createApp` in `src/app.ts` (when mounting a router), and hand it on as an
   argument. Never read `process.env` anywhere else.
3. **Writable paths.** A key that names a directory must be covered by the writability check
   and, when the image defaults it, sit under a declared `VOLUME`. See the guards:
   `test/image.test.ts` checks the `Dockerfile` defaults, `test/writable.test.ts` the check in `src/lib/writable.ts`.
4. **Test it.** Add cases to `test/config.test.ts` through `loadConfig` with a literal
   environment, never by mutating `process.env`.
5. **Document it.** Add it to `.env.example` and `wiki/environments/env.md` in the same
   commit, and to `wiki/environments/deployment.md` if the image sets it.
   An operator-facing key also goes in `skills/server-expressjs-run-server/SKILL.md`.

## Verification

- `npm run check` (type check, then the Vitest suite) exits 0. It needs Node 22 and `npm ci`.
