# Changelog 1.10.0

Released: 2027-01-02

The central server keeps the wear history of MCIdentityProfessions. MCIdentityProfessions 0.4.0 needs this version
when it stores on the central server.

## Added

- `/api/mcidentity/v1/profession-wears` records what a player wears, adds online time and reads the totals and the
  newest wears. See [Central API](../../../../information/central-api.md).

## Removed

- `POST /api/mcidentity/v1/profession-logs` and its table.
