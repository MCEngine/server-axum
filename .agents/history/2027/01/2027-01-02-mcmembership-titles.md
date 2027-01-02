---
name: MCMembership Titles
description: Record of the title table of MCMembership and memberships that name a title by id, released as 1.9.0.
tags:
  - agents/history
date: 2027-01-02
related:
  - "[[repository-map]]"
---

# MCMembership Titles

An AI said a title "vip" existed when the database had no rows, because MCMembership had no title table. Titles are now rows of their own.

- Migration `042` adds `mcmembership_titles` and recreates the two membership tables with `title_id`. It drops their rows: the family is not in production and no old rows are carried over.
- `src/modules/central/membership/` serves the titles and an `expire` route, which answers each ended membership to one caller only.
- Tests: `tests/server/central_membership.rs`, run on SQLite only.
- Released as 1.9.0, for MCMembership 5.0.0.
