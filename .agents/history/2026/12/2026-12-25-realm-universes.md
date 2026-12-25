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

## Verification

- `cargo fmt --check`, `cargo clippy` and `cargo test` pass on SQLite.
- Not verified: PostgreSQL, MySQL and MariaDB, for want of a server.
