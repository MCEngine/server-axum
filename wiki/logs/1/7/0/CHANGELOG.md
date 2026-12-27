# Changelog 1.7.0

Released: 2026-12-27

The central server stores which software each game server runs, so the world plugins can show how much each software is
played. MCMultiverse 0.16.0 and MCRealm 0.17.0 need this version when they store on the central server.

## Added

- `PUT /api/mcmultiverse/activity/server-types` and `PUT /api/mcrealm/activity/server-types` store what a server runs,
  and `POST` on the same routes reads it. A row is added only when the software changes. The name is free text, so new
  software needs no new version. See [Central API](../../../../information/central-api.md).

## Upgrading

1. Back up the database, then start this version. Migration 040 adds two small tables. No row changes.
2. Update the plugins on the game servers. MCMultiverse 0.15.0 and MCRealm 0.16.0 keep working on this version.

To go back, start 1.6.1 with the older plugins on the same database. It ignores the two new tables.
