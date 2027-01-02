# Changelog 1.13.0

Released: 2027-01-02

The central server keeps every clear of an MCQuest quest. MCQuest 0.3.0 needs this version when it stores on the central
server.

## Added

- `POST /api/mcquest/players/{player}/clears/{quest}` records one clear. Nothing deletes it. See
  [Central API](../../../../information/central-api.md).
- The progress of a quest has `startedAt`. It is optional when saved, so MCQuest 0.2.0 keeps working.
