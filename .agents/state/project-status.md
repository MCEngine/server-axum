---
name: Project Status
description: Current state of the server-axum repository, including implemented capabilities, build and test health, and versions, as last verified.
tags:
  - agents/state
updated: 2026-12-28
---

# Project Status

> [!abstract] Snapshot
> Version 1.7.0. The whole server is Rust; the TypeScript server is gone. There is no CI workflow.

## Implemented

- `/api/v1`: `identity`, `auth`, `product`, `source`, `fleet`, `audit`, `news`: complete, see [[repository-map]]
- Central routes of every plugin family, with MCPass, MCBackpack, MCAchievement and MCParty, and the brain: complete
- Migrations 001 to 041 on SQLite, PostgreSQL, MySQL 8 and MariaDB: complete, see [[persistence-rules]]
- Container image: written, never built, see [[container-image]]

## Build and Test Health

| Check | Command | Last Result | Verified |
|-------|---------|-------------|----------|
| Lint | `cargo clippy --all-targets -- -D warnings` | pass | 2026-12-27 |
| Tests, SQLite | `cargo test` | pass, 1039 tests | 2026-12-27 |
| Tests, PostgreSQL, MySQL, MariaDB | `cargo test` with `TEST_*` | pass, 214 server tests on each | 2026-12-27 |
| Audit | `cargo audit` | nothing reported | 2026-12-24 |

## Last Change

- [[2026-12-28-plugin-log|2026-12-28 Plugin Log]]
- [[2026-12-27-activity|2026-12-27 Activity]]
- [[2026-12-26-data-integrity|2026-12-26 Data Integrity]]
- [[2026-12-26-lease-renewal|2026-12-26 Lease Renewal]]
- [[2026-12-26-agent-limits|2026-12-26 Agent Limits]]
- [[2026-12-26-account-names|2026-12-26 Account Names]]
