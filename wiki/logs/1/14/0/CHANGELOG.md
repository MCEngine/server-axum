# Changelog 1.14.0

Released: 2027-01-02

The central server stores MCIdentity identity keys. MCIdentity 10.0.0 needs this version when it stores on the central
server.

## Added

- Routes for identity keys, the key a player wears, and the switch `drop_on_death`. See
  [Central API](../../../../information/central-api.md).

## Changed

- The stats routes of a player act on the key they wear.

## Removed

- `POST /v1/players`. Stats saved through it are not carried over.
