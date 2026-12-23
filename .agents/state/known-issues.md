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

## A new PostgreSQL database cannot be migrated ^postgresql-boolean-default

- **Where:** `src/db/migrations/001-initial.ts`, the `is_primary` and `is_latest` columns
- **Symptom:** the first start on an empty PostgreSQL database fails with `column "is_primary" is of type boolean but default expression is of type integer`, because the default is written as `0`.
- **Evidence:** [[2026-12-23-skill-item-length]]

## The disk storage driver is single-instance ^disk-storage

- **Where:** `src/storage/`
- **Symptom:** artifacts written to disk are not shared between instances.
- **Evidence:** [[repository-map]]
