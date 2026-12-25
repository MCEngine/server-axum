# Changelog 1.1.0

Released: 2026-12-26

Fixes from a security check of the server, and universes for MCRealm. The current plugins need this version when they
store on the central server.

## Added

- A realm of MCRealm holds universes, and a universe holds worlds. The name of a world is unique inside its universe.
  Every realm gets the universe `main`, with the worlds it had.
- `drop_on_death` of a world, for MCRealm and MCMultiverse.
- Locks for open backpacks of MCBackpack, and the skill code of a slot of MCIdentitySkills.
- `PUT /api/v1/me/password` changes a password and signs out the other devices.
- `TRUSTED_PROXY_HOPS` and `REGISTRATION_ENABLED`, see [the environment variables](../../../../environments/env.md).

## Changed

- `MCCENTRAL_SERVER_API_KEY` is optional and has at least 32 characters. Issue one key for each game server instead.
- `NEWS_AUTHORS` holds account ids, not handles.
- `NODE_ENV` is `production` when it is not set.
- 60 brain questions or log searches a minute for each key, 20 sign-ins a minute for each address. Other central
  requests are no longer counted.
- A user owns at most 5 organizations.
- TLS to PostgreSQL, MySQL and MariaDB uses a post-quantum key exchange when the database can do it. MySQL accounts with
  `caching_sha2_password` need TLS.

## Fixed

- Two game servers could take the items of one backpack twice, or change one wallet at once and make money.
- A game server that stalled could write an old inventory over a newer one.
- A key for `mcagents` could read the log of MCLog.
- A stranger could fill the memory with large requests, and any account could fill the disk with mirrored files.
- An old refresh token signed out every device of its owner.
- A name anybody could take over decided who writes news.
- A client could choose the address the limits count, through `X-Forwarded-For`.
- A crafted jar could show the checks other files than Java reads.

## Removed

- `PUT` and `DELETE /api/mcrealm/realms/{id}/worlds/{id}`. Put a world in a universe instead.

## Upgrading

1. Back up the database and the storage folder.
2. Behind a reverse proxy, set `TRUSTED_PROXY_HOPS=1`. Without it all visitors share one limit.
3. Replace a master key of less than 32 characters, or leave it out and issue keys.
4. Replace the handles in `NEWS_AUTHORS` with account ids.
5. Rename worlds and realms whose names differ only in case, then start the new version. It migrates the database by itself.
