---
name: 0009 Rust and axum Decision
description: Why the server is rewritten in Rust with axum, and which parts of the TypeScript server stay a contract.
tags:
  - agents/decision
date: 2026-12-24
status: accepted
---

# Rust and axum

## Context

The owner asked for the Express server to become a Rust server, in the repository renamed to `MCEngine/server-axum`. Plugins, the panel and the plugin manager already use the server, and deployments hold data.

## Decision

- One crate with one binary, `server-axum`, on axum and Tokio. The modules keep the names they had.
- The contract stays: HTTP paths, answers and error codes, environment variables (also `NODE_ENV`), the SQL schema with its migration table, and the formats of passwords, tokens, central keys and stored artifacts. An existing database and volume open unchanged.
- The TypeScript code stays in `legacy-ts/` as the reference while modules are ported, and leaves with the last one.

## Consequences

- Vectors made by Node prove the formats, in tests beside the code.
- Zod messages, JavaScript number formatting and Express entity tags are part of the contract, so `src/http/validate.rs` and `src/util/js.rs` follow them.
- Some behavior of the framework is not kept: paths are case-sensitive, `OPTIONS` has no automatic answer, and a compressed request body is refused.
- [[0004-native-module-install]] no longer applies.
