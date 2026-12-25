---
name: Realm Universes
description: Added universes inside realms, world folders with slashes, and a setting for items dropped on death.
tags:
  - agents/history
date: 2026-12-25
related:
  - "[[2026-12-25-security-audit]]"
---

# Realm Universes

## Changes

- A world says whether a player who dies there drops the items: `drop_on_death` and `PUT /worlds/{id}/drop-on-death` (migration 028).
- A realm holds universes and a universe holds worlds (migration 029). `PUT /universes/{id}/worlds/{id}` replaces `PUT` and `DELETE /realms/{id}/worlds/{id}`. `GET /universe-worlds` reads every place at once.
- A world folder of MCRealm may be a path, such as `realms/season/main/farm`. A segment is never `..`, empty or hidden.
- Names of worlds, realms and universes that differ only in case are taken on every database.

## Verification

- `cargo fmt --check`, `cargo clippy` and `cargo test` pass on SQLite.
- Not verified: PostgreSQL, MySQL and MariaDB, for want of a server.
