---
name: Known Issues
description: Known bugs, limitations, and technical debt currently present in the repository.
tags:
  - agents/state
updated: 2026-12-25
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

## Sources of Modrinth, Hangar and GitHub releases always fail ^sources

- **Where:** `src/modules/source/`
- **Symptom:** such a reference fetches JSON metadata and ends in 422 `not_a_jar`.
- **Evidence:** [[2026-12-24-rust-server]]

## Sessions are not revoked when a refresh token is reused ^refresh-reuse

- **Where:** `src/modules/auth/`
- **Symptom:** a rotated refresh token is refused, but its session stays. The refresh cookie always lasts 30 days, whatever the token lifetime is.
- **Evidence:** [[2026-12-24-rust-server]]

## Unlisted products open to every read token ^unlisted

- **Where:** `src/modules/product/`
- **Symptom:** any token with `artifact:read` can download an unlisted product when it knows the address.
- **Evidence:** [[2026-12-24-rust-server]]

## Released names can be taken at once ^released-names

- **Where:** `src/modules/identity/`
- **Symptom:** a handle or slug that was given up is free immediately. A second email address can never become the primary one.
- **Evidence:** [[2026-12-24-rust-server]]

## Large numbers and NUL characters end in 500 ^numbers

- **Where:** `src/modules/`
- **Symptom:** a number over 32 bits for an `integer` column, a NUL character on PostgreSQL, and a plugin id over 64 characters are database errors and not 400.
- **Evidence:** [[2026-12-24-rust-server]]

## A jar stays in the storage when the database fails ^orphan-jar

- **Where:** `src/modules/product/`
- **Symptom:** an upload stores the file first. When the insert fails, nothing deletes it.
- **Evidence:** [[2026-12-24-rust-server]]

## Ids that differ only by case are one on MySQL and MariaDB ^case

- **Where:** `src/modules/central/`
- **Symptom:** the columns compare without case, so for example the achievements `First` and `first` share a row.
- **Evidence:** [[2026-12-24-rust-server]]

## A date at the edge of the calendar ends in 500 ^calendar-edge

- **Where:** `src/util/clock.rs`
- **Symptom:** a date such as `9999-12-31T23:59:59-23:59` passes the last year when it is moved to UTC. By its documentation the conversion panics then. Only that request fails, with 500 and not 400. It was found by reading and never run. `checked_to_offset` in `Timestamp::parse` would fix it.
- **Evidence:** [[2026-12-25-security-audit]]
