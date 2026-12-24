---
name: Container Image
description: How the Dockerfile of server-axum builds and runs the service, including the volume, defaults and healthcheck.
tags:
  - agents/domain
  - area/docker
related:
  - "[[0003-container-image-shape]]"
  - "[[0006-writable-paths]]"
source-paths:
  - Dockerfile
  - .dockerignore
  - tests/server/repository.rs
updated: 2026-12-24
---

# Container Image

`Dockerfile` has two stages: `build` on the newest stable `rust:{version}-slim-trixie`, and `runtime` on `debian:trixie-slim` with the binary and the CA certificates. Human deployment notes are in `wiki/environments/deployment.md`.

## Rules and Invariants

- The runtime stage sets `NODE_ENV=production`, `PORT=3000`, `STORAGE_DIR=/data/storage` and `DATABASE_URL=file:/data/app.sqlite`. Every writable default is under `VOLUME ["/data"]`, which `tests/server/repository.rs` checks: [[0006-writable-paths]]. ^volume-rule
- It runs as uid 1000, the uid of the earlier Node image, so an existing volume stays writable.
- The binary is PID 1 and gets SIGTERM itself.
- `HEALTHCHECK` runs `server-axum healthcheck`, which asks `/health/ready`, so the image needs no curl. Readiness is what orchestrators gate on: [[0003-container-image-shape]].
- Migrations run at startup; there is no separate step.
- `.dockerignore` lets only `Cargo.toml`, `Cargo.lock` and `src/` through, so no secret reaches the build.
