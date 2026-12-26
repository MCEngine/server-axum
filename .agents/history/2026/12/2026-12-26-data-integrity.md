---
name: Data Integrity
description: Record of the chest writes that need the lock of the world, the parcels that keep items on their way, and the list of access rules, released as 1.5.0.
tags:
  - agents/history
date: 2026-12-26
related:
  - "[[repository-map]]"
---

# Data Integrity

Plan, in this order: chest writes only for the server that has the world, items on their way kept in the database, all access rules in one read, release 1.5.0. The plugins that use it are MCMultiverse 0.14.0 and MCRealm 0.15.0.

### Task 1, `fix/chest-lock`

- `PUT` and `DELETE` of a chest checked only that no other instance had a live lease, and MCMultiverse worlds had no check. A server that lost a world could still write old items.
- `WorldWriter::require` in `src/modules/central/universe/world_guard.rs` checks the lock in the transaction of the write and locks its row: the session of the world for MCMultiverse, the lease for MCRealm.
- Breaking for MCMultiverse before 0.14.0, which sends no `server_id`, and for MCRealm before 0.15.0 on a server without instances, which sends one it has no lease for.
- Tests: `only_the_server_that_holds_a_world_writes_its_chests`, `a_world_that_changes_hands_keeps_the_chest_of_its_new_server`, `only_the_instance_that_has_a_world_loaded_writes_its_chests`.
