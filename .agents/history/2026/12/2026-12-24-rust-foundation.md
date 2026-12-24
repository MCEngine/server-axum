---
name: Rust Foundation
description: Started the Rust rewrite of the server with the shared structure, the database layer, the guards and the news module.
tags:
  - agents/history
date: 2026-12-24
related:
  - "[[0009-rust-and-axum]]"
  - "[[0010-own-layer-over-sqlx]]"
---

# Rust Foundation

## Changes

- Moved the TypeScript server to `legacy-ts/` and added the crate `mcengine-server-axum` with the binary `server-axum`.
- Ported the configuration, the request pipeline, the database layer with every migration, storage, sessions and tokens, the services of `identity`, `auth` and `audit`, the central keys and their guard, `news`, health and meta.
- Added tables and scopes for MCPass, MCBackpack and MCAchievement (migrations 018 to 020), and account types of 50 characters in every family (021).
- The other modules are wired stubs: [[module-conventions]].
- The image is built from `rust` and runs on `debian:trixie-slim`.

## Verification

- The schema equals the one the TypeScript server makes on SQLite, PostgreSQL and MySQL 8, and a database it migrated opens and gets only 018 to 021.
- MariaDB never worked in the TypeScript server, whose first migration it refuses. It works now.
- Signatures, passwords, access tokens and entity tags made by Node are accepted or matched.

## Differences on purpose

- A body over the limit answers 413 `payload_too_large` and no longer 500.
- An IPv4 address written as IPv6 no longer passes the check for private addresses.
- One request under `/api/mcagents` counts once against the rate limit, no longer twice.
