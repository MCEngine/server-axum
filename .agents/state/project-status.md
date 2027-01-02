---
name: Project Status
description: Current state of the server-axum repository, including implemented capabilities, build and test health, and versions, as last verified.
tags:
  - agents/state
updated: 2027-01-02
---

# Project Status

> [!abstract] Snapshot
> Version 1.18.0. The whole server is Rust; the TypeScript server is gone. There is no CI workflow.

## Implemented

- `/api/v1`: `identity`, `auth`, `product`, `source`, `fleet`, `audit`, `news`: complete, see [[repository-map]]
- Central routes of every plugin family, with MCPass, MCBackpack, MCAchievement and MCParty, and the brain: complete
- Migrations 001 to 042 on SQLite, PostgreSQL, MySQL 8 and MariaDB: complete, see [[persistence-rules]]
- Container image: written, never built, see [[container-image]]

## Build and Test Health

| Check | Command | Last Result | Verified |
|-------|---------|-------------|----------|
| Lint | `cargo clippy --all-targets -- -D warnings` | pass | 2026-12-28 |
| Tests, all four databases | `cargo test` with `TEST_*` | pass, 1056 tests | 2026-12-28 |
| Tests, SQLite only | `cargo test` | pass | 2027-01-02 |
| Audit | `cargo audit` | nothing reported | 2026-12-24 |

## Last Change

- [[2027-01-02-agent-modalities|2027-01-02 Agent Modalities]]
- [[2027-01-02-central-pages|2027-01-02 Central API Pages]]
- [[2027-01-02-pass-rewards|2027-01-02 Pass Rewards]]
- [[2027-01-02-plugin-statistics|2027-01-02 Plugin Statistics]]
- [[2027-01-02-membership-history|2027-01-02 Membership History]]
- [[2027-01-02-mcquest-clears|2027-01-02 MCQuest Clears]]
- [[2027-01-02-mcstory-delete|2027-01-02 MCStory Delete and Rename]]
- [[2027-01-02-rune-delete|2027-01-02 Rune Delete]]
- [[2027-01-02-achievement-definitions|2027-01-02 Achievement Definitions]]
- [[2027-01-02-mcpass-names|2027-01-02 MCPass Pass Names]]
- [[2027-01-02-mcmembership-titles|2027-01-02 MCMembership Titles]]
- [[2026-12-28-plugin-log|2026-12-28 Plugin Log]]
- [[2026-12-27-activity|2026-12-27 Activity]]
- [[2026-12-26-data-integrity|2026-12-26 Data Integrity]]
- [[2026-12-26-lease-renewal|2026-12-26 Lease Renewal]]
- [[2026-12-26-agent-limits|2026-12-26 Agent Limits]]
- [[2026-12-26-account-names|2026-12-26 Account Names]]
