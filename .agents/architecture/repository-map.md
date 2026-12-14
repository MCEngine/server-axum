---
name: Repository Map
description: What lives where in server-expressjs, the stack, the package scripts, the version carrier and what is deliberately absent.
tags:
  - agents/domain
  - area/architecture
related:
  - "[[app-structure]]"
  - "[Run the Checks](../skills/run-the-checks/SKILL.md)"
  - "[[container-image]]"
source-paths:
  - package.json
  - tsconfig.json
  - src/
updated: 2026-12-05
---

# Repository Map

`MCEngine/server-expressjs`, package `@mcengine/server-expressjs`, MIT license, is the central Express server behind MCPluginManager. Human overview: `wiki/information/overview.md`.

## Identity

- Clients of the HTTP API: `MCEngine/plugin-manager`, `MCEngine/client-reactjs`, and the MCEngine-family Minecraft plugins that use the central routes.
- Version carrier: `version` in `package.json` (`0.7.0`). Each version has a change log at `wiki/logs/{Major}/{Minor}/{Patch}/CHANGELOG.md`.

## Stack

- Node `>=22` (`engines`), ES modules, Express 5, TypeScript 5.8 in strict mode with `noUncheckedIndexedAccess` and `exactOptionalPropertyTypes`.
- Runtime dependencies: `better-sqlite3`, `busboy`, `express`, `jose`, `kysely`, `mysql2`, `pg`, `zod`.
- Tests: Vitest with Supertest. Commands: [Run the Checks](../skills/run-the-checks/SKILL.md).

## Structure

| Path | Role |
|------|------|
| `src/index.ts` | Loads config, listens, shuts down on SIGTERM |
| `src/app.ts` | Builds the app from its dependencies and never listens |
| `src/config.ts` | The environment schema and the only reader of `process.env` |
| `src/errors.ts` | `ApiError` and one constructor per status |
| `src/http/` | Request context, error handler, one-file multipart, route params |
| `src/routes/` | `health.ts` (liveness and readiness) and `meta.ts` (`GET /api/v1/meta`) |
| `src/lib/` | Logger, ULIDs, clock, version compare, zip reader, private-range check, vectors, writable-path check |
| `src/db/` | Typed schema, dialect types, connection factory, plugins, migrator, `migrations/`, `insertSerial`: [[persistence-rules]] |
| `src/storage/` | Generated storage keys, disk and memory drivers |
| `src/modules/identity/` | Accounts, profiles, handles, emails, orgs, membership, settings |
| `src/modules/auth/` | Passwords, OAuth identities, sessions, scoped API tokens, guards, demo account |
| `src/modules/product/` | The catalogue and `jar.ts` with the upload checks |
| `src/modules/fleet/` | Registered servers, inventory and desired-state payload |
| `src/modules/audit/` | Two event tables, written from the route layer |
| `src/modules/source/` | Mirroring an artifact from an external site |
| `src/modules/news/` | News with Markdown bodies, written by `NEWS_AUTHORS` |
| `src/modules/central/` | Plugin central data, one folder per plugin family, plus the `ask_global` brain, behind `MCCENTRAL_SERVER_API_KEY` |
| `test/` | Vitest suites and helpers |
| `Dockerfile` | Container image: [[container-image]] |
| `.env.example` | Template of every environment key |
| `wiki/` | Human documentation |

## Deliberately Absent

- Rate limiting, though the contract specifies the limits.
- Artifact signing.
- Redirect re-validation and a DNS-pinning fetch agent for external fetches.
- An OAuth provider redirect. `linkIdentity` and `signInWithIdentity` exist and are tested.
- A CORS layer: [[0008-no-cors-layer]].
- A CI workflow. There is no `.github/` directory.
- The disk storage driver is single-instance.
