# MCBackpack

[Back to Central Plugin API](../central-api.md)

Under `/api/mcbackpack`, with camelCase fields. A backpack is
`{uuid, textureValue, hasPassword, size, contents, accountType, accountUuid}`.

| Method | Path | Body | Answer |
|---|---|---|---|
| `POST` | `/backpacks` | `{uuid, texture, size, accountType?, accountUuid?}` | `204`. One that exists stays as it is |
| `GET` | `/backpacks/{uuid}` | | The backpack; `404 backpack_not_found`, here and below |
| `DELETE` | `/backpacks/{uuid}` | `{server_id}` | `204`, for the holder of the lock only; `409 lock_lost` for any other |
| `PUT` | `/backpacks/{uuid}/owner` | `{accountType, accountUuid}` | `{claimed}`: `false` when it has an owner already |
| `PUT` | `/backpacks/{uuid}/password` | `{rawPassword}` | `204` |
| `DELETE` | `/backpacks/{uuid}/password` | `{rawPassword}`, or `{force: true}` without one | `{success}`: `false` for a wrong password |
| `POST` | `/backpacks/{uuid}/password/verify` | `{rawPassword}` | `{valid}`; `true` when there is no password |
| `POST` | `/backpacks/{uuid}/lock` | `{server_id, stale_seconds?, renew?}` (1 to 3600, default 30) | `{backpack}` with its contents when the lock was free, own, or older than `stale_seconds`; `409 backpack_locked` otherwise. With `renew: true` it only refreshes an own lock, or `409 lock_lost` |
| `DELETE` | `/backpacks/{uuid}/lock` | `{server_id}` | `204`; only the holder releases |
| `PUT` | `/backpacks/{uuid}/contents` | `{contents, server_id, release?}`; `contents` may be `null` | `204`; `409 lock_lost`, and nothing is written, unless `server_id` holds the lock. `release: true` ends the lock with the write |
| `PUT` | `/backpacks/{uuid}/texture` | `{texture}` | `204` |
| `GET` | `/accounts/{type}/{uuid}/backpacks` | `?limit`, at most and by default 500 | `{backpacks}`, oldest first |

A backpack is open on one server at a time. A server locks it before it shows the contents, renews the lock while it is
open, and writes with `release`. `server_id` is a UUID the game server makes at each start, so a server that was away
too long cannot write old items over new ones. `contents` has at most 16000000 characters.

The server hashes a password and never answers the hash. A password has at most 1024 characters and a texture at most
16000.
