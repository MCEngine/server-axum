---
name: Agent Entry File
description: Entry point for AI agents working in the server-expressjs repository. Summarizes the repository and links to detailed docs, skills, current state, and history.
tags:
  - agents/entry
updated: 2026-12-05
---

# Agent Entry File

> [!info] Audience
> This file and everything under `.agents/` are written for AI agents working in this repository. Human-facing documentation lives in `README.md` and `wiki/`.

`MCEngine/server-expressjs`, published as `@mcengine/server-expressjs`, is the central Express server behind MCPluginManager. It holds accounts and organizations, the artifact catalogue that organizations publish plugin and mod jars to, the scoped tokens a Minecraft server downloads with, and the fleet control plane. It also serves central storage for the MCEngine-family Minecraft plugins.

## Tech Stack

- Node 22 or later, ES modules, Express 5, TypeScript 5.8 in strict mode, from `package.json`
- Kysely over SQLite, PostgreSQL, MySQL and MariaDB; Zod for the environment schema
- `@noble/post-quantum` for the ML-DSA-65 signatures of issued central API keys
- Vitest with Supertest; Docker image on `node:22-bookworm-slim`

## Repository Map

| Path | Purpose |
|------|---------|
| `src/app.ts`, `src/index.ts`, `src/config.ts` | App factory, entry point, the only environment reader |
| `src/modules/` | `identity`, `auth`, `product`, `source`, `fleet`, `audit`, `news`, `central` |
| `src/db/` | Kysely schema, dialects, migrations |
| `src/storage/` | Artifact storage drivers |
| `test/` | Vitest suites and helpers |
| `skills/` | Published skills for users of the server, one job per file |
| `wiki/` | Human docs and changelogs (`wiki/logs/`) |

## Key Boundaries

- `createApp()` never listens, and only `src/config.ts` reads the environment: [Application Structure](.agents/architecture/app-structure.md).
- Only `src/db/` knows which SQL provider runs: [Persistence Rules](.agents/database/persistence-rules.md).
- The HTTP API is a contract for its clients: [API Contract Rules](.agents/api/api-contract-rules.md).
- Never build a filesystem path from user input: [Security Invariants](.agents/security/security-invariants.md).

## External Integrations

- `MCEngine/plugin-manager` and `MCEngine/client-reactjs` call the `/api/v1` API: [API Contract Rules](.agents/api/api-contract-rules.md).
- MCEngine-family plugins call the central routes under `src/modules/central/`, guarded by `MCCENTRAL_SERVER_API_KEY`: [Repository Map](.agents/architecture/repository-map.md).

## Documentation

- [Repository Map](.agents/architecture/repository-map.md): layout, stack, absent features
- [Application Structure](.agents/architecture/app-structure.md): composition, layering, errors
- [API Contract Rules](.agents/api/api-contract-rules.md): contract and docs that move
- [Persistence Rules](.agents/database/persistence-rules.md): schema, migrations, providers
- [Security Invariants](.agents/security/security-invariants.md): rules never to relax
- [Domain Invariants](.agents/domain/domain-invariants.md): account, org, catalogue facts
- [Testing Rules](.agents/testing/testing-rules.md): suites and guards
- [Container Image](.agents/docker/container-image.md): Dockerfile rules

## Skills

For changing this repository:

- [Run the Checks](.agents/skills/run-the-checks/SKILL.md): typecheck and test
- [Add an API Module](.agents/skills/add-api-module/SKILL.md): new `/api/v1` module
- [Add a Central Plugin Family](.agents/skills/add-central-plugin-family/SKILL.md): central routes for a plugin
- [Add a Database Migration](.agents/skills/add-migration/SKILL.md): schema change
- [Add an Environment Variable](.agents/skills/add-environment-variable/SKILL.md): new config key
- [Maintain Agent Docs](.agents/skills/maintain-agent-docs/SKILL.md): keep these docs current

For using the server (published, public contract only):

- [server-expressjs-run-server](skills/server-expressjs-run-server/SKILL.md): start and configure it
- [server-expressjs-call-central-api](skills/server-expressjs-call-central-api/SKILL.md): call the central plugin routes
- [server-expressjs-manage-central-keys](skills/server-expressjs-manage-central-keys/SKILL.md): issue and revoke central keys
- [server-expressjs-publish-artifact](skills/server-expressjs-publish-artifact/SKILL.md): upload a jar
- [server-expressjs-download-artifact](skills/server-expressjs-download-artifact/SKILL.md): download and verify a jar

## State and History

- [Project Status](.agents/state/project-status.md): current state of the repository
- [Open Work](.agents/state/open-work.md): in-progress and planned work
- [Known Issues](.agents/state/known-issues.md): known bugs and limitations
- [History Index](.agents/history/history-index.md): chronological record of changes
- [Decisions Index](.agents/decisions/decisions-index.md): significant technical decisions

## Working Rules

- Before starting a task, read Project Status and Open Work.
- After changing the repository, update the affected `.agents/` files and add a history entry, as described in [Maintain Agent Docs](.agents/skills/maintain-agent-docs/SKILL.md).
