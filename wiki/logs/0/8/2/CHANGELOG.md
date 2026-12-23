# Changelog — 0.8.2

**2026-12-23** — The server runs on a new PostgreSQL database.

## Fixed

- The first start on an empty PostgreSQL database failed at migration `001-initial`.
- On PostgreSQL, sizes, quotas and wallet amounts are numbers. They were read as text.
- On PostgreSQL, the audit trail of an organization opens. It answered 500.

## Changed

- `version` in `package.json` from `0.8.1` to `0.8.2`.

## Upgrading

Nothing to do. Existing SQLite, MySQL and MariaDB databases do not change.
