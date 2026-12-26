# Changelog 1.5.0

Released: 2026-12-26

A game server that lost a world or stopped at a bad moment can no longer lose, double or overwrite items. MCMultiverse
0.14.0 and MCRealm 0.15.0 need this version when they store on the central server.

## Added

- Items that leave an account for the ground or for another account are kept as a parcel until they arrived. A snapshot
  takes `sent` and `received`, deleting an account takes `sent` and `heir`, and `/item-parcels` serves the rest.
- `GET /world-access-rules` and, under `/api/mcrealm`, `GET /realm-access-rules` answer every rule at once.

## Changed

- **Breaking:** writing or deleting a chest works only for the server that has the world. MCMultiverse names its
  `server_id` and must hold the session of the world, else the answer is `409 session_lost`. MCRealm names the server that
  has the lease, or no server when it runs without instances, else the answer is `409 world_leased_elsewhere`.

## Fixed

- A list of access rules that named a rule twice stored it twice.

## Upgrading

1. Stop the game servers that use MCMultiverse or MCRealm. MCMultiverse before 0.14.0 cannot write chests to this
   version, and neither can MCRealm before 0.15.0 on a server without instances.
2. Back up the database, then start this version. Migration 037 adds two tables, `mcmultiverse_item_parcels` and
   `mcrealm_item_parcels`, and changes no other.
3. Start the game servers with the new plugins.

To go back, start 1.4.0 with the older plugins on the same database. It ignores the two tables. Items that wait in them
wait until 1.5.0 runs again.
