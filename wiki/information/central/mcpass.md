# MCPass

[Back to Central Plugin API](../central-api.md)

Under `/api/mcpass`, with camelCase fields.

| Method | Path | Body | Answer |
|---|---|---|---|
| `GET` | `/accounts/{type}/{uuid}/passes` | | `[{id, accountType, accountUuid, mcpassId, active, points, timeEnd, level}]` |
| `POST` | `/accounts/{type}/{uuid}/passes` | `{mcpassId}` | `204`; gives the pass. One the account has stays as it is |
| `GET` | `/accounts/{type}/{uuid}/passes/active` | | The active pass; `404 no_active_pass` |
| `PUT` | `/accounts/{type}/{uuid}/passes/active` | `{mcpassId}` | `204`; `404 pass_not_found`, here and below, when the account does not have the pass |
| `DELETE` | `/accounts/{type}/{uuid}/passes/active` | | `204`; no pass is active |
| `GET` | `/accounts/{type}/{uuid}/passes/{pass_id}` | | One pass |
| `POST` | `/accounts/{type}/{uuid}/passes/{pass_id}/points` | `{amount}` | `204`; adds, or takes with a negative amount. The points stay between 0 and 2147483647 |
| `PUT` | `/accounts/{type}/{uuid}/passes/{pass_id}/points` | `{points}` | `204` |
| `PUT` | `/accounts/{type}/{uuid}/passes/{pass_id}/time-end` | `{timeEnd}`, ISO 8601 with an offset, or `null` for no end | `204` |
| `POST` | `/accounts/{type}/{uuid}/passes/{pass_id}/level` | `{expected, level}` | `204`; `409 level_changed` when the level is not `expected` any more |
| `GET` | `/definitions` | | `[{id, headTexture, currency, levelCost, maxLevel, name}]`; a blank `name` means the id |
| `GET` | `/definitions/{pass_id}` | | One definition; `404 pass_definition_not_found`, here and below |
| `PUT` | `/definitions/{pass_id}` | `{headTexture}` | `204`; creates the definition or changes its texture |
| `PUT` | `/definitions/{pass_id}/currency` | `{currency, levelCost, maxLevel}` | `204`; what a level costs |
| `PUT` | `/definitions/{pass_id}/name` | `{name}` | `204`; the display name, 1 to 64 characters. The id stays |
| `GET` | `/definitions/{pass_id}/items/pages` | | `{pages}`: the number of the last page, 0 without one |
| `GET` | `/definitions/{pass_id}/items/{page}` | | `{contents}`; `404 pass_page_not_found` |
| `PUT` | `/definitions/{pass_id}/items/{page}` | `{contents}` | `204` |
| `DELETE` | `/definitions/{pass_id}` | | `204`; deletes the pass with its items, costs, seasons, rewards and progress, also from the accounts that own it |
| `GET` | `/definitions/{pass_id}/season` | | `{startsAt, endsAt, cost}`, in milliseconds since 1970 or `null`; `404 pass_season_not_found` |
| `PUT` | `/definitions/{pass_id}/season` | `{startsAt, endsAt, cost}` | `204`; when the pass runs, and what a reward costs unless it has a cost of its own |
| `GET` | `/definitions/{pass_id}/costs` | | `[{page, slot, cost}]` of the rewards with a cost of their own |
| `PUT` | `/definitions/{pass_id}/costs/{page}/{slot}` | `{cost}`, at most 2000 characters | `204` |
| `DELETE` | `/definitions/{pass_id}/costs/{page}/{slot}` | | `204`; the cost of the pass counts again |
| `GET` | `/accounts/{type}/{uuid}/passes/{pass_id}/rewards` | | `[{page, slot, collected}]`: what the account unlocked |
| `POST` | `/accounts/{type}/{uuid}/passes/{pass_id}/rewards/{page}/{slot}` | | `{changed}`: `false` when it is unlocked already |
| `PUT` | `/accounts/{type}/{uuid}/passes/{pass_id}/rewards/{page}/{slot}` | `{collected}` | `{changed}`: `false` when it is marked so already or not unlocked |
| `DELETE` | `/accounts/{type}/{uuid}/passes/{pass_id}/rewards/{page}/{slot}` | | `204`; locks it again |
| `POST` | `/accounts/{type}/{uuid}/passes/{pass_id}/points/take` | `{points}` | `{changed}`: `false`, and nothing is taken, without enough points |
| `GET` | `/accounts/{type}/{uuid}/passes/{pass_id}/progress` | | `{"kill:zombie": 7}`: what the account did |
| `POST` | `/accounts/{type}/{uuid}/passes/{pass_id}/progress` | `{amounts: {"kill:zombie": 3}}`, at most 200 tasks | `204`; adds to it |

A pass id has at most 255 characters and cannot be `active`. A texture has at most 16000 characters.
