# Fetching External Sources

[Back to README](../../README.md)

A few routes make the server call an address that a caller chose. The server can reach what the caller cannot: a
database in its private network, or the metadata service of the cloud. So **it connects to public addresses only.**

| Route | What it calls |
|---|---|
| `POST /api/v1/sources/resolve` | The site of a source, or the address of a `direct_url` |
| `POST /api/mcagents/ask_global` and `POST /api/mcagents/knowledge` | The AI API in `api_url` |

## What an Address Goes Through

The code is `src/util/net.rs`.

| Rule | Answer when it fails |
|---|---|
| It is `https`, without a user or password in it | `400 unsafe_source_url`, or `400 unsafe_api_url` for an AI API |
| It is no private, local, reserved or multicast address, IPv4 or IPv6, also when IPv4 is written as IPv6 | the same |
| It is not `localhost` or a name under `.localhost` or `.internal` | the same |
| **Every** address its name resolves to is public | the same |
| The addresses are checked again when the server connects, so a name cannot change its answer in between | `400 source_unreachable`, or `502 ai_api_failed` |

The server uses no proxy for these requests, because a proxy would look the name up itself.

**Redirects.** A source may redirect up to 20 times, and each address on the way passes all the rules. An AI API may not
redirect at all, because the request carries the key of the caller. The address in `CENTRAL_OPENROUTER_URL` is chosen by
the operator and may be private.

## What a Source Goes Through

- A reference that is not an address has a shape that is checked before it goes into one, so `../` in it leads nowhere:
  `400 invalid_source_ref` (`src/modules/source/references.rs`).
- The answer has at most 128 MiB, counted while it arrives, whatever the source declares: `413 source_too_large`.
- The source has 30 seconds. A failure is `400 source_unreachable` with the reason and is not repeated.
- The file passes the same checks as an [upload](artifact-upload.md#what-an-upload-goes-through), 4 to 7.
- One account mirrors 2 files at a time and all accounts together 6, or the answer is `429 rate_limited`. One account
  that mirrored 1 GiB in 24 hours gets `507 mirror_quota_exceeded`.
- A mirrored file is deleted after 24 hours, when the next one is fetched.
- A `serverId` must be a server of the caller, or the answer is `404 server_not_found`.

## Verifying

| Rule | Test |
|---|---|
| Private and public addresses are told apart | `cargo test --lib tells_private_addresses_from_public_ones` |
| A name needs public addresses only | `cargo test --lib refuses_a_name_unless_every_address_is_public` |
| Redirects are checked | `cargo test --lib checks_every_redirect_like_the_first_address` |
| The connection is checked too | `cargo test --lib connects_to_no_private_address_whatever_was_checked_before` |
| A reference stays in its place | `cargo test --lib refuses_a_reference_that_would_lead_elsewhere` |
| A false length does not help | `cargo test --lib counts_what_arrives_whatever_was_declared` |
| The whole route | `cargo test --test server source::` |

## Ask Before You Change

- Allowing `http`, or a private address for a test.
- Adding a kind of source whose reference is not checked.
- Skipping the checks of a jar because its site is trusted.

## Open

- **The limit of files at once counts for one process.** Two servers on one database allow twice as many.
- **IPv6 addresses that stand for an IPv4 one behind a gateway**, `64:ff9b::/96` and `2002::/16`, count as public. It
  matters only in a network with such a gateway.
