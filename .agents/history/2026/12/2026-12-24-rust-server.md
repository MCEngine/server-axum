---
name: Rust Server
description: Finished the Rust rewrite, removed the TypeScript server and released version 1.0.0 under the name server-axum.
tags:
  - agents/history
date: 2026-12-24
related:
  - "[[2026-12-24-rust-foundation]]"
  - "[[0009-rust-and-axum]]"
---

# Rust Server

## Changes

- Ported `auth`, `identity`, `audit`, `product`, `source`, `fleet`, every central family and the brain. Added the routes of MCPass, MCBackpack and MCAchievement.
- Added migration 022, long texts on MySQL and MariaDB, and let unique keys decide requests that race.
- Deleted `legacy-ts/`. The porting guide became [[module-conventions]].
- Rewrote the wiki, `README.md` and `skills/`. The differences from 0.8.2 are in `wiki/logs/1/0/0/CHANGELOG.md`.

## Verification

- Tests pass on SQLite, PostgreSQL, MySQL 8 and MariaDB.
- 1098 requests over 154 routes, sent to both servers: every status is equal. Besides random ids, the wording of 5 validation answers differs.
- The Java clients of MCPass 0.13.0, MCBackpack 4.1.0 and MCAchievement 0.8.0 work against the binary, and the storage tests of MCRealm 0.6.0 give the same result as against the TypeScript server.
- A database of 0.8.2 was taken over with its accounts, jar and central key.
- Not verified: the container image was not built, and no hosted database was used.
