---
name: 2026-12-23 Skill Item Length Task Record
description: Equipped skills accept a whole serialized item instead of at most 255 characters, with one entry per task.
tags:
  - agents/history
  - area/central
date: 2026-12-23
---

# Task: room for a whole skill item in an equipped slot

## Why

MCIdentitySkills stores the serialized item in a slot. The route and the column both stopped at
255 characters, so a server with `database.type: central` could not equip a skill.

## Tasks

| # | Title | Branch |
|---|---|---|
| 1 | Accept and store a whole skill item | `fix/skill-item-length` |
| 2 | Release 0.8.1 | `release/0.8.1` |

### Task 1: fix/skill-item-length

- `src/modules/central/identity/routes.ts`: each slot kind has its own value schema. A skill item is bounded by the request body, a rune code stays at 255.
- Migration `017-skill-items` rebuilds `mcidentity_equipped_skills` with a long text `item_code`. `down` deletes the items the narrow column cannot hold.
- Verified: `npm run check` (422 tests) and `npm run build`. On PostgreSQL 16, migrations `003` and `017` ran alone, up, down and up again, with a 90,000 character item. MySQL and MariaDB were not run.
- Found: a new PostgreSQL database fails at `001-initial`, see [[known-issues#^postgresql-boolean-default]]. Not changed here.
- Left: `PUT` replaces whatever is in the slot, and the client reads the slots first, so two servers equipping the same slot at once can still overwrite each other.

### Task 2: release/0.8.1

- `version` in `package.json` and `package-lock.json` from `0.8.0` to `0.8.1`, and the changelog in `wiki/logs/0/8/1/`.
