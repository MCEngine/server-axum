# MCQuest

[Back to Central Plugin API](../central-api.md)

Under `/api/mcquest`, with camelCase fields. A quest id has 1 to 64 characters: `a-z`, `0-9`, `_` and `-`. `scope` is the
realm, or empty.

| Method | Path | Body | Answer |
|---|---|---|---|
| `GET` | `/quests` | | `{quests: [{id, definition}]}`; `definition` is JSON only the plugin reads |
| `PUT` | `/quests/{id}` | `{definition}` | `204` |
| `DELETE` | `/quests/{id}` | | `204`, or `404`; progress and places go too, clears stay |
| `GET` | `/players/{player}/progress` | | `{rows: [{questId, scope, period, status, count, attempts, successes, deadline, startedAt}]}` |
| `PUT` | `/players/{player}/progress/{id}` | `{scope, period, status, count, attempts, successes, deadline, startedAt?}` | `204` |
| `POST` | `/players/{player}/clears/{id}` | `{scope, period, startedAt, endedAt}` | `204`; one record of a clear, which nothing deletes |
| `POST` | `/quests/{id}/places` | `{scope, player, max}` | `{claimed}`; atomic, and a player who has a place keeps it |
| `GET` | `/quests/{id}/places?scope=` | | `{taken}` |
