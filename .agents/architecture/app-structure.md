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
updated: 2026-12-25
---

# Application Structure

## Composition

* **`app(state)` in `src/app.rs` puts the routes together and never binds a port.** Listening is `src/main.rs` alone, so a test drives the whole server in its own process.
* **`AppState` in `src/state.rs` is the only way to reach the outside**: configuration, logger, clock, database, storage and network. There is no global state. A test passes stand-ins.
* **`src/config.rs` is the only reader of the environment.** It validates everything once at startup and names every wrong key at once.
* **The central routes always exist.** Without `MCCENTRAL_SERVER_API_KEY` only issued keys open them. They live in `src/modules/central/`, one folder per plugin family, at the paths the plugins already call, not under `/api/v1`.

## Request pipeline

`serve_with` in `src/http/pipeline.rs` wraps every route. It gives the request an id and the address of its client, removes a slash at the end of the path, runs the request in a task of its own so that it finishes when the client leaves, turns an `Error` or a panic into the error envelope, logs it, and adds the `ETag`.

**Bodies are read last.** `JsonBody` in `src/http/body.rs` is an extractor and the last argument of a handler, so every guard runs first. Its limit is 1 MB, or the `BodyLimit` a guard put into the extensions. The central guard has to hash the body of a signed request; it reads one only for a key that is in force, and puts it back.

**Counting tries.** `WindowLimiter` in `src/util/rate_limit.rs` counts by any text. `RequestContext::origin()` is the text of a client: its address, or its `/64` with IPv6.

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
