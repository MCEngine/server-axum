---
name: Plugin Log
description: Record of the storage for the event log and the audit log of every plugin that MCLibs writes, released as 1.8.0.
tags:
  - agents/history
date: 2026-12-28
related:
  - "[[repository-map]]"
  - "[[2026-12-27-activity]]"
---

# Plugin Log

The owner wants a log in every plugin, as detailed as the one of MCMultiverse and MCRealm. Plan, in this order: the storage here, release 1.8.0, then MCLibs 0.14.0, which records for every plugin.

### Task 1, storage

- `src/modules/central/plugin_log/` serves `/api/mclibs/log` behind the scope `mclibs`, with migration `041`. One table for every plugin, because MCLibs is the only writer and the entries have one shape. MCMultiverse and MCRealm keep their own tables.
- Every entry has an id from the game server, so a batch that is sent twice changes nothing.
- `servers.rs` moved from `activity/` to `central/`, because both check which key speaks for a server.
- Tests: `tests/server/central_plugin_log.rs`.

### Task 2, release

- Released as 1.8.0. MCLibs 0.14.0 keeps its log on the disk of the game server until this version runs, so the order of the update does not matter.
