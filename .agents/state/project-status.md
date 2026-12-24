---
name: Project Status
description: Current state of the server-expressjs repository, including implemented capabilities, build and test health, and versions, as last verified.
tags:
  - agents/state
updated: 2026-12-24
---

# Project Status

> [!abstract] Snapshot
> Version 0.8.2. The platform API and the central plugin routes are implemented, with post-quantum issued keys. There is no CI workflow. The git history carries no tags in this clone.

## Implemented Capabilities

- Accounts, organizations, sessions and scoped tokens: complete, see [[domain-invariants]] and [[security-invariants]]
- Product catalogue with jar inspection, versions addressed by path: complete, see [[0002-version-addressed-by-path]]
- Fleet control plane, audit trails, external source resolver, news: complete, see [[repository-map]]
- Central plugin routes behind `MCCENTRAL_SERVER_API_KEY` (MCIdentity family, economy family, MCAgents, MCMembership, MCAgents chat, MCPackage, MCLog, MCStory, MCMultiverse, MCRealm) and the `ask_global` brain: complete, see `wiki/information/central-api.md`
- Post-quantum issued central keys, rate limit, world and realm open, close and access rules, memberships, MCRealm instances, leases, tickets and world bundles: complete, see [[2026-12-06-realm-multiverse-access]]
- Skills for users of the server in `skills/`: complete
- Optional demo account: complete, see [[0007-demo-account]]
- Container image: complete, see [[container-image]]

## Build and Test Health

| Check | Command | Last Result | Verified |
|-------|---------|-------------|----------|
| Typecheck and tests | `npm run check` | pass, 424 tests | 2026-12-24 |
| Build | `npm run build` | pass | 2026-12-24 |

## Versions and Environment

- `version` `0.8.2` and `engines.node` `>=22` in `package.json`; dependencies pinned by `package-lock.json`.
- Base image `node:22-bookworm-slim` in `Dockerfile`.

## Last Change

- [[2026-12-24-agent-skills|2026-12-24 Agent Skills]]
