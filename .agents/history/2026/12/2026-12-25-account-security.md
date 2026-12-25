---
name: Account Security
description: Closed the findings of the security audit on requests, central keys, sign-in, sessions, organizations, news and the database connection.
tags:
  - agents/history
date: 2026-12-25
related:
  - "[[2026-12-24-rust-server]]"
  - "[[security-invariants]]"
---

# Account Security

## Changes

- Bodies were read before any check, so strangers could fill the memory. `JsonBody` is now an extractor with a size and a time, and the central guard reads the headers first. Central bodies may have 64 MB. An upload has a limit for the whole form.
- The central limit of 1200 requests a minute refused saves of busy servers. Now only brain questions and log searches are counted for each key, 60 a minute, and 30 wrong credentials for each address. The handler finds the caller as `Extension<CentralCaller>`.
- The master key was needed for issued keys to work and could have 16 characters. It is optional and has at least 32. A signed request from before a restart could be sent again; it is refused now.
- `X-Forwarded-For` was believed from anybody. `TRUSTED_PROXY_HOPS` says how much of it counts.
- Registering and signing in had no limit. An address has 20 tries a minute, and the queue for hashing refuses after 10 seconds. `REGISTRATION_ENABLED` closes registration.
- An old refresh token signed out every device. A replaced token that comes back late ends its own session only (migration 030). Signing out works with the cookie alone, and the cookie lasts as long as the token. `PUT /me/password` is new.
- An added address that nobody proved blocked its owner from registering. It no longer does. A user owns at most 5 organizations and has at most 5 addresses, may leave an organization, and an avatar is `https`.
- `NEWS_AUTHORS` held handles, which others can take over. It holds account ids. A removed author can no longer edit, and any author can hide an article.
- TLS to PostgreSQL, MySQL and MariaDB uses aws-lc with a post-quantum key exchange, `mysql-rsa` is gone, and the server warns about a remote database whose certificate is not checked.
- `NODE_ENV` is `production` by default. `/health/ready` shows no database error. Of IPv6 only `2000::/3` counts as public.

## Verification

- `cargo fmt --check`, `cargo clippy` and `cargo test` pass on SQLite.
- Not verified: PostgreSQL, MySQL and MariaDB, for want of a server, and a real TLS connection to one. `cargo audit` was not installed.
