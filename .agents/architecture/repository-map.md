---
name: Repository Map
description: What lives where in server-axum, the stack, the dependency rule, the version carrier and what is deliberately absent.
tags:
  - agents/domain
  - area/architecture
related:
  - "[[app-structure]]"
  - "[Run the Checks](../skills/run-the-checks/SKILL.md)"
  - "[[container-image]]"
source-paths:
  - Cargo.toml
  - src/
updated: 2026-12-24
---

# Repository Map

`MCEngine/server-axum` (until the rename: `MCEngine/server-expressjs`), crate `mcengine-server-axum`, binary `server-axum`, MIT license, is the central server behind MCPluginManager. Human overview: `wiki/information/overview.md`.

## Identity

- Clients of the HTTP API: `MCEngine/plugin-manager`, `MCEngine/client-reactjs`, and the MCEngine-family Minecraft plugins that use the central routes.
- Version carrier: `version` in `Cargo.toml` (and in `Cargo.lock`). Each version has a change log at `wiki/logs/{Major}/{Minor}/{Patch}/CHANGELOG.md`.

## Stack

- Rust edition 2024, axum on Tokio, sqlx with a thin layer of its own: [[0009-rust-and-axum]], [[0010-own-layer-over-sqlx]].
- `fips204` for ML-DSA-65 signatures, `jsonwebtoken` for access tokens, `scrypt` for passwords, `reqwest` for outgoing requests.

## Dependency rule

- Every dependency is the newest stable release, `Cargo.lock` is committed, and the `Dockerfile` names the newest stable Rust and Debian. ^dependency-rule
- After `cargo update`, `cargo audit` reports nothing. Install it with `cargo install cargo-audit --locked`. A crate that is reported as unmaintained is replaced: `chrono` became `time` for that reason.
- `cargo update --verbose` lists what a newer release exists for. `generic-array` and `matchit` stay behind because the crates that use them pin them.
- Add a dependency only when the standard library and the crates that are there do not do the job.

## Structure

| Path | Role |
|------|------|
| `src/main.rs` | Serves, or runs `central-key` or `healthcheck` |
| `src/app.rs`, `src/state.rs` | The routes, and what services work with: [[app-structure]] |
| `src/config.rs` | The only reader of the environment |
| `src/error.rs` | `Error` and one constructor per status |
| `src/http/` | Pipeline, extractors, validation, uploads |
| `src/routes/` | `health.rs` and `meta.rs` (`GET /api/v1/meta`) |
| `src/util/` | Logger, ULIDs, clock, versions, zip directory, address check, vectors, JavaScript number and text rules |
| `src/db/` | Statements, rows, one engine per provider, migrations: [[persistence-rules]] |
| `src/storage/` | Disk and memory storage of artifacts |
| `src/cli/` | The `central-key` command |
| `src/modules/identity/` | Accounts, profiles, handles, emails, organizations, settings |
| `src/modules/auth/` | Passwords, linked identities, sessions, API tokens, actor extractors, demo account |
| `src/modules/product/` | The catalogue and the checks of an upload |
| `src/modules/fleet/` | Registered servers, inventory and desired state |
| `src/modules/audit/` | Two event tables, written from routes |
| `src/modules/source/` | Mirroring an artifact from another site |
| `src/modules/news/` | News, written by `NEWS_AUTHORS` |
| `src/modules/central/` | One folder per plugin family, `keys/` and the guard, behind `MCCENTRAL_SERVER_API_KEY` |
| `tests/server/` | Tests of the whole server: [[testing-rules]] |
| `legacy-ts/` | The TypeScript server that is being ported: [[module-porting]] |
| `wiki/` | Human documentation |

## Deliberately Absent

- Rate limiting under `/api/v1`, though the contract specifies the limits. Central routes have it.
- Artifact signing.
- Redirect re-validation and a DNS-pinning fetch agent for external fetches.
- An OAuth provider redirect. `link_identity` and `sign_in_with_identity` exist.
- A CORS layer: [[0008-no-cors-layer]].
- A CI workflow. There is no `.github/` directory.
- Storage shared between instances.
