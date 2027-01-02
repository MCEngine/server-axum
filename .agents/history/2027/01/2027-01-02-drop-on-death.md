---
name: 2027-01-02 Profession Drop On Death
description: drop_on_death of a profession, 1.11.0.
---

# Profession Drop On Death

- Migration 047 adds `mcidentity_professions.drop_on_death`, false by default.
- SQLite reads a flag only under an `is_` or `has_` name, so the query aliases the column.
