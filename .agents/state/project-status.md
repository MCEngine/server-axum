---
name: Project Status
description: Current state of the server-axum repository, including implemented capabilities, build and test health, and versions, as last verified.
tags:
  - agents/state
updated: 2026-12-24
---

# Project Status

> [!abstract] Snapshot
> Version 0.8.2. The server is being rewritten in Rust. The foundation is done and the feature modules are being ported from `legacy-ts/`: [[module-porting]]. There is no CI workflow.

## Implemented in Rust

- Configuration, request pipeline, errors, validation, uploads, storage, health, meta: complete, see [[app-structure]]
- Database layer and migrations 001 to 021 on four providers: complete, see [[persistence-rules]]
- Sessions, API tokens, the demo account, and the services of `identity` and `audit`: complete, without their routes
- Central keys, signatures, replay guard, rate limit, the `central-key` command: complete
- News: complete
- Container image: written, see [[container-image]]

## Still Only in TypeScript

- Routes of `auth`, `identity` and `audit`; `product`, `source`, `fleet`; every central family; the brain.

## Build and Test Health

| Check | Command | Last Result | Verified |
|-------|---------|-------------|----------|
| Lint | `cargo clippy --all-targets -- -D warnings` | pass | 2026-12-24 |
| Tests, four databases | `cargo test` | pass, 163 tests | 2026-12-24 |
| Audit | `cargo audit` | nothing reported | 2026-12-24 |

## Last Change

- [[2026-12-24-rust-foundation|2026-12-24 Rust Foundation]]
