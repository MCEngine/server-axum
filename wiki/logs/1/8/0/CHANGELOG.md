# Changelog 1.8.0

Released: 2026-12-28

The central server stores the event log and the audit log of every plugin. MCLibs 0.14.0 needs this version when it
stores on the central server.

## Added

- `POST /api/mclibs/log/record` stores what the plugins of a game server recorded, `POST /api/mclibs/log/entries` reads
  it, the newest first, and `POST /api/mclibs/log/prune` deletes what is too old. The key needs the scope `mclibs`. See
  [Central API](../../../../information/central-api.md).

## Upgrading

1. Back up the database, then start this version. Migration 041 adds two tables. No row changes.
2. Update MCLibs and the plugins on the game servers. Older versions keep working on this version. MCLibs 0.14.0 on an
   older server works too: its log waits on the disk of the game server until this version runs.

To go back, start 1.7.0 on the same database. It ignores the two new tables.
