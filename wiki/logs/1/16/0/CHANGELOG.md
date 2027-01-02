# Changelog 1.16.0

Released: 2027-01-02

The central server adds up what every plugin logs, so reports over a month or a year cost a few rows to read.

## Added

- `POST /api/mclibs/log/statistics`: how often something happened and how much it was about, for any days, months and
  years, by type, player, subject or time. MCLibs 0.19.0 uses it. See [Central API](../../../../information/central-api.md).
- `DELETE /api/mcbackpack/backpacks/{uuid}`, for MCBackpack 4.12.0.
- `DELETE /api/mcagents/models` and `PUT /api/mcagents/prompts`, for MCAgents 10.5.0.

Counting starts with this version. Entries from before it are not counted.
