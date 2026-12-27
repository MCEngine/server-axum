# Changelog 1.6.0

Released: 2026-12-27

The two world plugins can record what happens on their servers, and players can have void worlds of their own.
MCMultiverse 0.15.0 and MCRealm 0.16.0 need this version when they store on the central server.

## Added

- `/api/mcmultiverse/activity` and `/api/mcrealm/activity` store events, an audit log, the visits of players,
  measurements and calculated reports. A batch that is sent twice changes nothing, and an issued key can write only for
  its own servers. See [Central API](../../../../information/central-api.md).
- A world may have the environment `void`.
- `POST /api/mcmultiverse/.../personal-worlds` and `POST /api/mcrealm/.../personal-worlds` raise how many personal worlds
  an account may have.

## Upgrading

1. Back up the database, then start this version. Migration 038 adds the activity tables, migration 039 one column with
   the personal world limit. No row changes.
2. Update the plugins on the game servers. MCMultiverse 0.14.0 and MCRealm 0.15.0 keep working on this version.

To go back, start 1.5.0 with the older plugins on the same database. It ignores the new tables and the column. Move the
players out of void worlds first: the older plugins do not know that environment.
