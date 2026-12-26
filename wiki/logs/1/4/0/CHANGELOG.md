# Changelog 1.4.0

Released: 2026-12-26

A server of a realm network learns when another server had one of its worlds. MCRealm 0.14.0 needs this version when it
stores on the central server.

## Added

- `PUT /api/mcrealm/worlds/{world_id}/lease` renews the lease of a world only while it still names the server. It
  answers `409 lease_not_held` when another server had the world since.

## Upgrading

Start the new version. The database does not change.
