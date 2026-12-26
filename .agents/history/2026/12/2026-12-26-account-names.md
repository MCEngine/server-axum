---
name: Account Names
description: Added names, search and deletion of universe accounts, gave a chat session the plugin it is about, stored plugin settings, and stored parties.
tags:
  - agents/history
date: 2026-12-26
related:
  - "[[2026-12-25-realm-universes]]"
---

# Account Names

## Changes

- `universe_account_names` (migration 031) and its routes in `src/modules/central/universe/`. Storage stays keyed by type and id; the name is for search only.
- `DELETE /accounts/{type}/{uuid}` removes the pages, limits, membership, name and session of an account that ended, such as a disbanded party. It needs the session, like every write, and keeps the row in `universe_accounts`, which other plugins refer to.
- `GET /api/mcrealm/accounts/{type}/{uuid}/realms` tells MCRealm which realms still hold items before it deletes an account.
- `mcagentschat_sessions` holds `plugin` in place of `mode` (migration 032). MCAgentsChat has no ask mode any more, and a chat sends only the tools of one plugin.
- `plugin_settings` (migration 033), its routes in `src/modules/central/settings/` and the scope `mclibs`. MCLibs keeps the settings of every plugin there, and encrypts the secret ones first.
- `mcagents_modes` (migration 034) with `GET` and `POST /api/mcagents/modes`: how often a player is asked before an AI tool runs.
- `mcparty_parties`, `mcparty_members` and `mcparty_returns` (migration 035) in `src/modules/central/mcparty/`, with the scope `mcparty`. A change of a party writes its row first, so two changes wait for each other on every database. A refused change answers 200 with an outcome.

## Verification

- `cargo fmt --check`, `cargo clippy` and `cargo test` pass on SQLite. The central, constraint and database tests pass on PostgreSQL, MySQL and MariaDB.
