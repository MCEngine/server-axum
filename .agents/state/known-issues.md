---
name: Known Issues
description: Known bugs, limitations, and technical debt currently present in the repository.
tags:
  - agents/state
updated: 2026-12-23
---

# Known Issues

## PANEL_ORIGIN is validated and never read ^panel-origin

- **Where:** `src/config.ts`
- **Symptom:** the variable is validated as a URL with a default and used by no code. It does not configure CORS.
- **Evidence:** [[0008-no-cors-layer]]

## The schema types are hand-written ^schema-drift

- **Where:** `src/db/schema.ts`
- **Symptom:** nothing keeps it in step with the migrations; drift is caught only where `test/db-constraints.test.ts` looks.
- **Evidence:** [[persistence-rules]]

## Audit trails are probably unreadable on MySQL and MariaDB ^mysql-json-parsed

- **Where:** `src/db/dialect.ts`, the `mysql2` pool, and `src/modules/audit/routes.ts`
- **Symptom:** not reproduced. `mysql2` parses JSON columns by default and the audit routes parse them again, which answered 500 on PostgreSQL before `postgresParser`.
- **Evidence:** [[2026-12-23-postgresql-support]]

## The disk storage driver is single-instance ^disk-storage

- **Where:** `src/storage/`
- **Symptom:** artifacts written to disk are not shared between instances.
- **Evidence:** [[repository-map]]
