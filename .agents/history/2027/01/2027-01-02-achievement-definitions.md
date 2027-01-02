---
name: Achievement Definitions
description: Central routes for MCAchievement definitions and progress per scope.
tags:
  - agents/history
date: 2027-01-02
---

# Achievement Definitions

- Migration 043 adds the definitions table and recreates `mcachievement_progress` with `scope` and `amount`, dropping what it held.
- Routes: definitions read, save and delete; progress delete.
- `cargo test` and `cargo clippy` passed with the default databases.
