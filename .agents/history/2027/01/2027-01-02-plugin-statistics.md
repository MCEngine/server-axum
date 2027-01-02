---
name: Plugin Statistics
description: Ready sums of the log of every plugin per day, month and year, 1.16.0.
tags:
  - agents/history
updated: 2027-01-02
---

# Plugin Statistics

Migration `052-central-plugin-statistic` adds `plugin_statistic`. `statistics::add` runs in the transaction that records
entries and counts only ids that were not stored before. Every entry counts in up to twelve rows: three buckets, its
player and all players, its subject and all subjects, so each question is one read by the primary key. `Insert::or_merge`
is the upsert that adds to a row. MCLibs 0.19.0 sends `day`, `subject` and `amount`; an older one is counted by its day
in UTC without them. Entries from before the update are not counted.

Also added: `DELETE /api/mcbackpack/backpacks/{uuid}`, `DELETE /api/mcagents/models` and `PUT /api/mcagents/prompts`.
