# Changelog 1.11.0

Released: 2027-01-02

The central server keeps `drop_on_death` of each profession. MCIdentityProfessions 0.5.0 needs this version when it
stores on the central server.

## Added

- `GET` and `PUT /api/mcidentity/v1/professions/{code}/drop-on-death`. False by default. See
  [Central API](../../../../information/central-api.md).
