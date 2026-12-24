# Changelog 1.0.0

Released: 2026-12-24

The server is written in Rust and is named `server-axum`. It stores the data of three more plugins, and it takes over
the database of version 0.8.2.

## Added

- Central routes for MCPass (`/api/mcpass`), MCBackpack (`/api/mcbackpack`) and MCAchievement (`/api/mcachievement`), and
  a key scope for each: `mcpass`, `mcbackpack`, `mcachievement`.
- Migrations `018` to `022`: the tables of the three plugins, 50 characters for the account types of MCEconomy and
  MCAgents, and long texts on MySQL and MariaDB.
- `server-axum healthcheck`, which the image uses for its health check.
- MariaDB works. The first migration failed there before.
- `409 server_url_taken` when an account registers a second server with the same address.

## Changed

- The repository is `MCEngine/server-axum`, before `MCEngine/server-expressjs`. The program is one binary,
  `server-axum`, without Node.
- `npm run central-key --` is now `server-axum central-key`, with the same arguments. In a container:
  `docker exec <name> server-axum central-key list`.
- JSON bodies on `/api/mcpass`, `/api/mcbackpack` and `/api/mcagents-chat` have at most 8 MB, as `/api/mcmultiverse` and
  `/api/mcrealm` had. Everywhere else the limit is 1 MB.
- Amounts of MCEconomy are exact up to 64 bits. Amounts over 2^53 were refused.
- MCEconomy and MCAgents take any account type of up to 50 characters.
- Downloading an unlisted or private product with a token needs the scope `artifact:read`.
- Paths are case-sensitive, `OPTIONS` has no automatic answer, and a compressed request body is not accepted.
- The server does not use an outgoing proxy to fetch external sources.

## Fixed

- A body over the limit answers `413 payload_too_large`. It answered 500.
- Two requests that create the same thing at once, such as a wallet, an account or a version, no longer end in a 500.
- A download that is in the events of a server no longer keeps its version from being deleted.
- A deletion the panel asked for survives the next report of the server.
- A request to `/api/mcagents` counts once against the rate limit. It counted twice.
- External sources: every redirect is checked, a name is checked again when the server connects, and a private IPv4
  address written as IPv6 is refused. The central brain follows no redirect.
- Times from MySQL have the same form as from the other databases.
- Long conversations, log entries and vectors fit on MySQL and MariaDB.

## Removed

- The npm package. Build the binary or the image from the repository.

## Upgrading

1. Back up the database and the storage folder. After the first start of 1.0.0, version 0.8.2 does not start on this
   database any more.
2. Build the new binary or image: [Run the server](../../../../../skills/server-axum-run-server/SKILL.md). Node is not
   needed any more.
3. Start it with the same environment, database and storage folder. It migrates a database of 0.8.2 by itself. No
   variable was added, renamed or removed, and the volume of the container is still `/data` for uid 1000.

Check three things:

- Scripts that call `npm run central-key` or `node dist/cli/central-key.js` need the new command.
- A game server that downloads a product which is not public needs a token with `artifact:read`.
- Clients that write a path in another case, or compress a body, have to stop.

Issued keys, API tokens, passwords and sessions stay valid.
