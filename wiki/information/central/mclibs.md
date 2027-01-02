# MCLibs

[Back to Central Plugin API](../central-api.md)

Under `/api/mclibs`. MCLibs keeps the settings of every plugin here, so all servers of a network share them.

| Method | Path | Body | Answer |
|---|---|---|---|
| `GET` | `/settings/{plugin}` | | `{settings: [{setting, value}]}`, empty for an unknown plugin |
| `PUT` | `/settings/{plugin}` | `{setting, value}` | `204`; takes the place of the setting and of everything below its path |
| `DELETE` | `/settings/{plugin}` | `{setting}` | `204`; also deletes everything below the path |

`plugin` has 1 to 64 characters and `setting` 1 to 190, such as `queue.workers`. `value` is JSON as text. MCLibs encrypts
tokens and passwords before it sends them, and this server cannot read them.

The log says what happened in every plugin, as an event log and an audit log. MCMultiverse and MCRealm keep theirs under
`/activity` instead.

| Method | Path | Body | Answer |
|---|---|---|---|
| `POST` | `/log/record` | `{server_id, instance_id, entries}`, 1 to 1000 entries | `{recorded}`; an entry that is sent again changes nothing |
| `POST` | `/log/entries` | `{audit, from, to, limit, plugin?, event_type?, player_id?, server_id?, min_severity?, before?}` | `{entries}`, the newest first |
| `POST` | `/log/prune` | `{audit, before, limit}`, `limit` up to 5000 | `{deleted}`; call it again until it is 0 |
| `POST` | `/log/statistics` | `{buckets, group, limit, plugin?, event_type?, player_id?, subject?, by_amount?}` | `{rows: [{name, event_type, times, amount_in, amount_out, first_at, last_at}]}` |

An entry is `{id, plugin, plugin_version, event_type, category, severity, source, occurred_at, player_id?, actor_type,
actor_id?, actor_name?, correlation_id?, attributes}`. `category` is `activity`, `operation`, `integrity` or `audit`, and
`audit` alone goes to the audit log. `severity` is `debug`, `info`, `warning`, `error` or `critical`. `attributes` has at
most 32 texts of 500 characters. `player_id` in a search finds what a player did and what was done to them. `before` is
`{at, id}` of the last entry of the page before, and `limit` is at most 500. Times are milliseconds since 1970.

While entries are recorded, the server adds them up for each day, month and year, so a question reads a few ready rows
and not the log. An entry may say `day` (such as `2027-01-02`, its day in UTC when left out), `subject` (what it was
about, such as a title, up to 64 characters) and `amount` (how much, below zero for what was taken). An entry whose
attribute `result` is `refused` or `failed` is not counted. The sums stay when the log is deleted.

`/log/statistics` adds up 1 to 400 `buckets`, each a day, a month (`2027-01`) or a year (`2027`). They must not overlap.
`group` says what one row is about: `type`, `player`, `subject` or `bucket`. The most `times` come first, or the largest
`amount_in` with `by_amount: true`; buckets are in order. `limit` is at most 2000.

The first issued key that writes for a `server_id` owns it until the key is revoked; another key gets `403 server_not_yours`.
