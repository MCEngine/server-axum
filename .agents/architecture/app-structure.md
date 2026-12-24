---
name: Application Structure
description: How the axum server is composed in server-axum, covering the state, the request pipeline, module layering, errors and audit recording.
tags:
  - agents/domain
  - area/architecture
related:
  - "[[repository-map]]"
  - "[[security-invariants]]"
source-paths:
  - src/app.rs
  - src/state.rs
  - src/main.rs
  - src/config.rs
  - src/error.rs
  - src/http/
updated: 2026-12-24
---

# Application Structure

## Composition

* **`app(state)` in `src/app.rs` puts the routes together and never binds a port.** Listening is `src/main.rs` alone, so a test drives the whole server in its own process.
* **`AppState` in `src/state.rs` is the only way to reach the outside**: configuration, logger, clock, database, storage and network. There is no global state. A test passes stand-ins.
* **`src/config.rs` is the only reader of the environment.** It validates everything once at startup and names every wrong key at once.
* **The central routes exist only when `MCCENTRAL_SERVER_API_KEY` is set.** They live in `src/modules/central/`, one folder per plugin family, at the paths the plugins already call, not under `/api/v1`.

## Request pipeline

`serve_with` in `src/http/pipeline.rs` wraps every route. It gives the request an id, reads a JSON body within its limit before any guard runs, removes a slash at the end of the path, runs the request in a task of its own so that it finishes when the client leaves, turns an `Error` or a panic into the error envelope, logs it, and adds the `ETag`.

## Module layering

A module under `src/modules/` is repository, service, routes, in that order of dependency.

* The repository holds every statement and knows no rules.
* The service holds every rule the database cannot carry, and knows nothing of HTTP.
* The routes hold parsing, answers, and what a caller needs to be allowed in.

## Errors

A route answers `crate::error::Error`. The constructors of `src/error.rs` make the ones a client may read. Anything else, such as a database error, becomes a bare `internal_error`, because its message can carry a piece of a query or a path; the log has it in full.

## Audit recording

* Audit events are recorded in routes, not services. The route is the only layer that knows both the actor and the subject.
* An audit write never fails a request. A failure goes to the log.

## Logging

`src/util/logger.rs` writes one JSON object per line. Warnings and errors go to standard error.
