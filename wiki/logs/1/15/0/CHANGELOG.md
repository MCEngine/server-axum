# Changelog 1.15.0

Released: 2027-01-02

The central server remembers every time an account got a title. MCMembership 5.2.0 needs this version when it stores on
the central server.

## Added

- `GET /api/mcmembership/memberships/history`: each time an account got a title, who gave it, when it should end, when it
  ended and why. See [Central API](../../../../information/central-api.md).
- `GET /api/mcmembership/memberships/counts`: how many times, the first and the last.
- `given_by` when a membership is saved.

## Removed

- The archive of ended memberships. Its rows are not carried over.
