---
name: Security Invariants
description: The security rules server-axum must never relax, covering storage paths, secret hashing, sign-in, guards and jar inspection.
tags:
  - agents/domain
  - area/security
related:
  - "[[domain-invariants]]"
source-paths:
  - src/util/zip.rs
  - src/util/net.rs
  - src/storage/mod.rs
  - src/modules/auth/actor.rs
  - src/modules/product/jar.rs
  - src/modules/central/guard.rs
  - src/http/body.rs
  - src/http/pipeline.rs
updated: 2026-12-25
---

# Security Invariants

Rules to keep. The threat models are `wiki/security/artifact-upload.md` and `wiki/security/external-fetch.md`; their Open sections name what is not defended yet.

## Paths and uploads

* **Never build a filesystem path from user input.** Uploaded filenames are stored as data.
  The path a file is written to is an opaque key from `generate_key()` in
  `src/storage/mod.rs`. This is the whole path-traversal defence and it has no exceptions.
* **MCRealm world bundles (`src/modules/central/mcrealm/bundles/`) are stored as given and
  never unpacked**, streamed through `Storage::put_stream` with a byte cap.
* **`src/util/zip.rs` never decompresses, and must not start.** Every fact the upload path
  needs is in the central directory. Extracting to learn a size is how a zip bomb wins.
* **The nine ordered upload checks live in `src/modules/product/jar.rs`.**
* **`/sources/resolve` goes through the private-range check in `src/util/net.rs`**, which keeps
  it from being SSRF. The check runs on the address, on every redirect, and again on the
  addresses the connection uses. Of IPv6 only `2000::/3` is public. The central brain uses the same check and follows no redirect.

## Secrets

* Passwords are hashed with scrypt (`src/modules/auth/password.rs`).
* API tokens and refresh tokens are stored as SHA-256 digests, with a separate non-secret
  prefix for lookup and display.
* A token is returned by exactly one route, once, at creation.
* Central API keys (`src/modules/central/keys/`) are ML-DSA-65 key pairs: only the public key
  is stored, `server-axum central-key create` prints the seed once, and every request is signed
  with a timestamp and a nonce that `replay_guard.rs` refuses to see twice. Verify the
  signature before admitting the nonce, so an unsigned request cannot burn one. Nonces are
  lost at a restart, so a signature from before the start is refused.

* **The scope of a family opens that family only.** The brain runs under `mcagents` and reads the
  log of MCLog only for a caller whose key also has `mclog`.

## Sign-in

* **A failed sign-in must not reveal which addresses are registered.** The unknown-account
  path verifies against a decoy hash so it costs the same as the wrong-password path, and
  both return the same code and the same words.
* **An access token being valid is not enough.** Every request re-checks that the session it
  names is still live, so signing out takes effect before the JWT expires.

* **Every route that hashes a password takes from `sign_ins` first** (`limit_sign_ins` in
  `src/modules/auth/routes.rs`). A hash costs memory and time, so the limit comes before it.
* **A replaced refresh token that comes back late ends its own session, never the others.**
  Otherwise an old cookie signs the owner out everywhere.
* **News authors are account ids, not handles.** A handle that was given up is free for anybody.
* **A client address comes from `X-Forwarded-For` only as far as `TRUSTED_PROXY_HOPS` goes**,
  counted from the right.

## Guards

`Session` and `require_scope` in `src/modules/auth/actor.rs` are different guards.
A person's session satisfies any scope. An API token satisfies only what it was granted, and
is refused where a person is required, so a leaked CI credential cannot mint itself a wider
one.

`require_central_key` in `src/modules/central/guard.rs` guards the central plugin routes. The
master key (`MCCENTRAL_SERVER_API_KEY`, bearer) opens every family; an issued key's signature
opens only its scopes. It looks at the headers first: a body is read only for a key in force.
Central bodies are read with `fields.strict()`, so unknown
fields are refused; keep new central schemas on it.
