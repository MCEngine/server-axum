---
name: Known Issues
description: Known bugs, limitations, and technical debt currently present in the repository.
tags:
  - agents/state
updated: 2026-12-24
---

# Known Issues

## PANEL_ORIGIN is validated and never read ^panel-origin

- **Where:** `src/config.rs`
- **Symptom:** the variable is validated as a URL with a default and used by no code. It does not configure CORS.
- **Evidence:** [[0008-no-cors-layer]]

## References are not enforced on MySQL ^mysql-references

- **Where:** `src/db/migrations/`
- **Symptom:** MySQL 8 ignores a reference in a column definition, so `on delete cascade` and foreign keys do nothing there. It was the same in the TypeScript server. A fix is a migration with table constraints for MySQL.
- **Evidence:** `tests/server/constraints.rs`

## The disk storage driver is single-instance ^disk-storage

- **Where:** `src/storage/`
- **Symptom:** artifacts written to disk are not shared between instances.
- **Evidence:** [[repository-map]]
