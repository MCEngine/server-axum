# MCMembership

[Back to Central Plugin API](../central-api.md)

Under `/api/mcmembership`, with snake_case fields. `account_type` has up to 100 characters and `account_uuid` up to 64.
A title has an `id` (UUID) that never changes, a unique `name` of 1 to 50 `a-z`, `0-9` or `_`, a `display_name` of up
to 64 characters, a `texture` (base64, up to 4000 characters, or `null`) and `created_at`. A membership is one title
an account holds; it is answered with `title_id` and, as `type`, the name of the title.

| Method | Path | Body or query | Answer |
|---|---|---|---|
| `GET` | `/titles` | | `{titles}`, by name |
| `POST` | `/titles` | `{id, name, display_name, texture}` | `{title}`; `409 title_name_taken` |
| `PUT` | `/titles/{id}` | `{name, display_name, texture}` | `{title}`; `404 title_not_found`, `409 title_name_taken` |
| `POST` | `/titles/delete` | `{id}` | `{deleted}`: false while somebody holds it |
| `GET` | `/titles/holders` | `?id&limit` | `{memberships}` that have not ended; at most 500 |
| `PUT` | `/memberships` | `{account_type, account_uuid, title_id, ended_time, given_by?}`; `null` never ends, `given_by` is who gave it, up to 64 characters | `{membership}`; replaces one of the same title; `404 title_not_found` |
| `GET` | `/memberships/find` | `?account_type&account_uuid&title_id` | `{membership}`; `404 membership_not_found` |
| `GET` | `/memberships` | `?account_type&account_uuid` | `{memberships}`, by title name |
| `POST` | `/memberships/archive` | `{account_type, account_uuid, title_id}` | `{archived}`: whether there was one to take away |
| `POST` | `/memberships/expire` | `{}` | `{memberships}` that had ended and this request took away; at most 500 |
| `GET` | `/memberships/history` | `?account_type&account_uuid&title_id&limit`, each optional; `limit` is 1 to 500, 100 by default | `{receipts: [{account_type, account_uuid, title_id, title, received_at, ends_at, ended_at, end_reason, given_by}]}`, newest first. One row for each time an account got a title. `end_reason` is `expired`, `revoked`, `replaced` by a later time, or `null` while it is held |
| `GET` | `/memberships/counts` | As above | `{counts: [{account_type, account_uuid, title_id, title, times, first_at, last_at}]}`, most times first |
