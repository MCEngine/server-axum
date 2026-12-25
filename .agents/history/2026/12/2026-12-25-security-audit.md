---
name: Security Audit
description: Closed the findings of the security audit on the central plugin routes, the catalogue, the mirrored sources and the fleet.
tags:
  - agents/history
date: 2026-12-25
related:
  - "[[2026-12-24-rust-server]]"
---

# Security Audit

## Changes

- MCBackpack: two servers could open one backpack and take its items twice. Contents need a lock now (migration 024).
- MCEconomy: a wallet was written as a whole, which duplicated money. `change_balances` replaces `set_wallet` and `insert_log` (migration 023). Entries of MCEconomySlayerRewards are kept for 90 days.
- MCMultiverse and MCRealm: a stalled server wrote old inventories over new ones. Each write needs the session now, `renew` never takes one over, and a chest needs the lease of its world. Contents may have 16000000 characters, because a refused save is an old inventory that comes back.
- MCAchievement: two servers deleted the achievements of each other. A write merges now.
- MCIdentity: servers wrote level, stats and slots over each other. `expected`, `stats/change`, `expect_empty` and the unique `skill_code` (migration 027) let a server see that it knew old values.
- Brain: a key for `mcagents` could read the log of MCLog. It needs `include_logs` and the scope `mclog`. The log search reads at most 5000 vectors, an AI answer 8 MB, a round 4 tool calls. `logs/prune` deletes old entries (migration 025).
- Sources: any account could fill the disk and the memory with mirrored files. They are in the database now (migration 026), are deleted after a day, and have limits.
- Fleet: a report deleted an install that was asked for, and one at the same moment undid a deletion.
- Catalogue: a deleted product kept its files and its share of the quota, a channel lost its latest version, and a token without `artifact:read` read private products.
- Jars: a crafted jar showed the checks another directory than Java reads.
- MySQL: a server that did not get the migration lock went on without it.

## Verification

- `cargo fmt --check`, `cargo clippy` and `cargo test` pass on SQLite.
- Not verified: PostgreSQL, MySQL and MariaDB, for want of a server.
