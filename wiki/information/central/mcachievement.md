# MCAchievement

[Back to Central Plugin API](../central-api.md)

Under `/api/mcachievement`, with camelCase fields.

| Method | Path | Body | Answer |
|---|---|---|---|
| `GET` | `/definitions` | | `{definitions: [{id, definition}]}`, by id |
| `PUT` | `/definitions/{id}` | `{definition}` | `204`; creates or replaces |
| `DELETE` | `/definitions/{id}` | | `204`; also deletes the progress every account has with it |
| `GET` | `/accounts/{type}/{uuid}/progress` | | `{progress: [{achievementId, scope, count, unlockedAt}]}`, empty for an unknown account |
| `PUT` | `/accounts/{type}/{uuid}/progress` | the same | `204`; adds to what the account has. The higher `count` and the earlier `unlockedAt` stay, and so does every record that is not named |
| `DELETE` | `/accounts/{type}/{uuid}/progress/{achievementId}?scope=` | | `204`; deletes that one record, the empty scope by default |

An `id` has 1 to 64 lower case letters, digits and underscores. `definition` is JSON text of at most 65000 characters
that only the plugin reads. `scope` is the part of a server, such as a realm id, or empty, and an achievement is in the
list once for each scope. `count` is 0 or more. `unlockedAt` is in milliseconds since 1970, or `null`.
