# MCStory

[Back to Central Plugin API](../central-api.md)

Under `/api/mcstory`. The stories MCStory writes and the achievements it awards. A story keeps the UUID MCStory gave it.
An achievement key has up to 64 lower case letters, digits and underscores, and an account holds each key once.

| Method | Path | Body or query | Answer |
|---|---|---|---|
| `POST` | `/stories` | `{id, title, content, account_type, account_uuid, source}`; both account fields `null` is a story about the world, one without the other is `400` | `201 {story}`; `409 story_exists` when the id is held |
| `GET` | `/stories` | `?limit` (1 to 100, default 10) | `{stories}`, newest first |
| `GET` | `/stories/{id}` | | `{story}`; `404 story_not_found` |
| `PUT` | `/stories/{id}` | `{title, content, account_type, account_uuid, source}`, the same rules as `POST` | `{story}` with its id and `created_at` kept; `404 story_not_found`, an update never creates |
| `GET` | `/accounts/{type}/{uuid}/stories` | `?limit` | `{stories}` about that account, newest first |
| `DELETE` | `/stories/{id}` | | `204`; `404 story_not_found` |
| `PUT` | `/accounts/{type}/{uuid}/achievements/{key}` | `{title, description, source}` | `201 {awarded: true, achievement}`; a repeat is `200 {awarded: false, achievement}` with the first award unchanged. A key keeps the title and description of its first award |
| `PUT` | `/achievements/{key}` | `{title, description?}` | `204`, renamed for every holder; `404 achievement_not_found` |
| `DELETE` | `/achievements/{key}` | | `204`, with every award of it; `404 achievement_not_found` |
| `GET` | `/accounts/{type}/{uuid}/achievements` | | `{achievements}`, oldest first |
