---
name: Identity Keys
description: Stats belong to identity keys, 1.14.0.
tags:
  - agents/history
updated: 2027-01-02
---

# Identity Keys

MCIdentity 10.0.0 gives stats to identity key items. Added migration `050-central-identity-keys` (`mcidentity_keys`,
`mcidentity_options`) and the key and `drop-on-death` routes. The stats routes read the worn key. `POST /v1/players` is
gone. `mcidentity_player_stats` stays in the database, unread. A boolean column name starts with `is_` so SQLite reads it
back as one.
