# Central Plugin API

[Back to README](../../README.md)

Every route the MCEngine plugins keep their data with. A plugin calls them when it has these settings
(`/mclibs settings set {Plugin} {setting} {value}`; MCLibs itself has them in its `config.yml`):

```yaml
database:
  type: "central"
central_server:
  url: "https://api.server.com"   # this server, no slash at the end
  token: ""                       # a key, see below
  timeout_seconds: 120
```

This is a second API beside the [API Contract](api-contract.md), with its own keys. Its basics hold here too: JSON,
`ETag`, `X-Request-Id`, and the [shape of an error](api-contract.md#errors). To write a client, follow
[Call the central API](../../skills/server-axum-call-central-api/SKILL.md), which has the signature and an example.

## Families

A family is the routes of one plugin or plugin group. The prefix of each is the one its plugin already calls.

| Prefix | Scope | Plugins |
|---|---|---|
| [`/v1`](#mcidentity) | `identity` | MCIdentity, MCIdentitySkills, MCIdentityRune, MCIdentityCosmetic |
| [`/api/economy`](#mceconomy-market-and-slayerrewards) | `economy` | MCEconomy, MCEconomyMarket, MCEconomySlayerRewards |
| [`/api/mcagents`](#mcagents) | `mcagents` | MCAgents, with the [central brain](#central-brain) |
| [`/api/mcmembership`](#mcmembership) | `mcmembership` | MCMembership |
| [`/api/mcagents-chat`](#mcagentschat) | `mcagents-chat` | MCAgentsChat |
| [`/api/mcpackage`](#mcpackage) | `mcpackage` | MCPackage |
| [`/api/mclog`](#mclog) | `mclog` | MCLog |
| [`/api/mcstory`](#mcstory) | `mcstory` | MCStory |
| [`/api/mcmultiverse`](#mcmultiverse-and-mcrealm) | `mcmultiverse` | MCMultiverse |
| [`/api/mcrealm`](#mcmultiverse-and-mcrealm) | `mcrealm` | MCRealm |
| [`/api/mcpass`](#mcpass) | `mcpass` | MCPass |
| [`/api/mcbackpack`](#mcbackpack) | `mcbackpack` | MCBackpack |
| [`/api/mcachievement`](#mcachievement) | `mcachievement` | MCAchievement |
| [`/api/mcparty`](#mcparty) | `mcparty` | MCParty |
| [`/api/mcquest`](#mcquest) | `mcquest` | MCQuest |
| [`/api/mclibs`](#mclibs) | `mclibs` | MCLibs, for the settings and the log of every plugin |

## Keys

A request carries one of two credentials in `Authorization`:

- `MCC-MLDSA65 key=...,ts=...,nonce=...,sig=...`, the signature of an issued key. It opens the scopes of that key, and
  the key can be revoked. Use it: one key for each game server.
- `Bearer <MCCENTRAL_SERVER_API_KEY>`, the master key. It opens every family, never expires, and travels in every
  request. Without the setting there is no master key, and only issued keys work.

An issued key is an ML-DSA-65 key pair (FIPS 204, a post-quantum signature). The server stores the public half only, so
neither its database nor a captured request can sign anything. A signature covers the method, the path with the query,
the time, a nonce and the hash of the body. The server refuses a time more than 60 seconds from its own clock, and a
nonce it has seen for that key. It forgets the nonces when it stops, so it refuses a signature made before its start.

[Manage central keys](../../skills/server-axum-manage-central-keys/SKILL.md) says how to issue, list and revoke them.

| Answer | When |
|---|---|
| `401 invalid_server_token` | The credential is missing, wrong, revoked, too old or used before |
| `403 scope_denied` | The key has no scope for this family. `details.scope` names it |
| `429 rate_limited` | One of the three below. `Retry-After` has the seconds to wait |

- The key asked the [central brain](#central-brain) or searched the log more than `MCCENTRAL_RATE_LIMIT_PER_MINUTE`
  times in a minute. No other request is counted, because a refused save loses what a player did.
- The address sent more than 30 wrong credentials in a minute. A valid key still works from there.
- The request was signed before the server started. Sign it again.

## Bodies

A JSON body has at most 64 MB, in every family, because a page of full shulker boxes is large. More is
`413 payload_too_large` with the limit in `details.limit`. A body has 30 seconds to arrive and one more for each
megabyte of the limit, or the answer is `400 incomplete_body`. The server looks at the key first and reads no body of a
stranger. Only a [world bundle](#world-bundles) has a limit of its own.

A wrong field is `400 validation_failed`. `/api/mcmultiverse` and `/api/mcrealm` also refuse a field they do not know;
the other families ignore it.

## Accounts and Ids

Most data belongs to an account: a type and a UUID. `player` with the UUID of the player is the usual one; `clan`,
`guild` or any type a plugin defines works the same. One UUID under two types is two accounts. In a path `{type}` is a
lower case letter and up to 49 lower case letters, digits or underscores, or `400 invalid_account_type`. `{uuid}` is a
UUID with hyphens in any case, stored in lower case, or `400 invalid_uuid`. A number in a path has at most 9 digits, or
`400 invalid_number`.

Unless a table says otherwise, a write answers `204` without a body, and a read that finds nothing answers `404` with a
code of its own.

## MCIdentity

Under `/v1`, with camelCase fields. Stats belong to identity keys. A player wears at most one key, and the stats routes
of a player act on that key. The profession, slot and cosmetic routes keep what they are given under the `{uuid}` of the
path; MCIdentityProfessions sends the UUID of the key for professions and their progress.

| Method | Path | Body | Answer |
|---|---|---|---|
| `POST` | `/v1/professions` | `{systemCode, displayName}` | `204`. A code already registered keeps its first name. |
| `GET` | `/v1/professions` | | `[{systemCode, displayName}]` |
| `POST` | `/v1/keys` | `{keyUuid, stats: {...}}` with the ten stats below | `204`. A key that exists keeps its stats |
| `GET` | `/v1/players/{uuid}/key` | | `{keyUuid}`; `404 key_not_worn` |
| `POST` | `/v1/players/{uuid}/key` | `{keyUuid}` | `204`. `404 key_not_found`, or `409 key_not_free` when the key is worn or the player wears one |
| `DELETE` | `/v1/players/{uuid}/key` | | `{keyUuid}` of the key taken off; `404 key_not_worn` |
| `GET` | `/v1/options/drop-on-death` | | `{enabled}`, `false` until set |
| `PUT` | `/v1/options/drop-on-death` | `{enabled}` | `204` |
| `GET` | `/v1/players/{uuid}/stats` | | `{statPoints, energy, health, food, strength, defense, wisdom, luck, agility, resilience}` |
| `PUT` | `/v1/players/{uuid}/stats` | all ten | `404 player_not_found` for a player who wears no key |
| `GET` | `/v1/players/{uuid}/stats/{key}` | | `{value}`; an unknown key is `400 unknown_stat` |
| `POST` | `/v1/players/{uuid}/stats/{key}/add` | `{amount}` | Added in one statement, so concurrent adds all land |
| `POST` | `/v1/players/{uuid}/stats/change` | `{changes: {"<stat>": amount}}` | All ten stats after the change. `409 not_enough`, and nothing changes, when a stat would fall below 0 |
| `GET` | `/v1/players/{uuid}/profession` | | `{professionCode}`; `404 profession_not_worn` |
| `PUT` | `/v1/players/{uuid}/profession` | `{professionCode}` | `422 unknown_profession` when the code is not registered |
| `GET` | `/v1/players/{uuid}/professions/{code}/progress` | | `{level, exp}`; `404 progress_not_found` when never worn |
| `PUT` | `/v1/players/{uuid}/professions/{code}/progress` | `{level, exp, expected?: {level, exp}}` | Creates or replaces. With `expected` only over that progress, or `409 progress_changed` |
| `POST` | `/v1/profession-wears` | `{playerUuid, professionCode?, cause}` | `{changed}` |
| `POST` | `/v1/profession-wears/time` | `{playerUuid, seconds}` | |
| `GET` | `/v1/profession-wears/totals?player=` | | `[{professionCode, wearers, times, playedSeconds}]` |
| `GET` | `/v1/profession-wears?profession=&limit=` | | the newest wears of a profession |
| `POST` | `/v1/skills`, `/v1/runes` | `{systemCode, displayName, item}` | Registering again replaces the name and item |
| `GET` | `/v1/skills`, `/v1/runes` | | `[{systemCode, displayName, item}]` |
| `DELETE` | `/v1/runes/{code}` | | Empties the slots that hold it; `404` `rune_not_found` |
| `GET` | `/v1/identities/{uuid}/skills`, `/v1/identities/{uuid}/runes` | | `{"<slot>": "<skillItem or runeCode>"}` |
| `PUT` | `/v1/identities/{uuid}/skills/{slot}` | `{skillItem, skill_code?, expect_empty?}`, `null` clears | `skillItem` is the whole serialized item, limited only by the size of the [body](#bodies). `409 already_equipped` when another slot holds the skill with that `skill_code` |
| `PUT` | `/v1/identities/{uuid}/runes/{slot}` | `{runeCode, expect_empty?}`, `null` clears | At most 255 characters |
| `GET` | `/v1/identities/{uuid}/cosmetics` | | `{skin, aura}`, both `null` when nothing is saved |
| `PUT` | `/v1/identities/{uuid}/cosmetics` | `{skin}` and/or `{aura}` | A field left out is kept; a field sent as `null` is cleared |

With `expect_empty: true` a slot is only filled: `409 slot_taken` when it holds something, and `409 already_equipped` when
another slot holds the same. Of two servers that equip at once, one is refused.

## MCEconomy, Market and SlayerRewards

One `POST` route for each plugin, with snake_case fields. `action` in the body names the operation; an unknown one is
`400 unknown_action` with the known ones in `details.known`. An amount of money is a whole number of up to 64 bits. The
answers write it as a text, and a request may use a text or a number.

### `POST /api/economy`

| `action` | Fields | Answer |
|---|---|---|
| `create_account` | `account_type`, `account_uuid` | `{account}`; an existing account is returned as it is |
| `get_account` | `account_type`, `account_uuid` | `{account}`, `null` when there is none |
| `create_currency` | `system_code`, `display_name`, `is_transferable` (default `true`) | `{currency}` with its numeric `id`; a known code has its name and flag updated |
| `get_currencies` | | `{currencies: [...]}` |
| `get_wallet` | `account_type`, `account_uuid`, `currency_id` | `{wallet}`, opened at `"0"` (with its account) the first time; `404 currency_not_found` |
| `change_balances` | `operation_id` (a UUID), `changes`, `logs` | `{applied: true, wallets}`, one wallet for each change and in their order; `409 balance_refused` |

`change_balances` is the only way to change money. It does everything or nothing, for at most 1000 changes and 1000
logs.

- A change is `{account_type, account_uuid, currency_id, amount, minimum?, maximum?, set?}`. `amount` is added, and a
  negative one is taken. With `set: true` it is the new balance. `minimum` (default 0) and `maximum` are the limits of
  the balance after the change. When one is passed, nothing changes and the answer is `409 balance_refused`.
- A log is `{account_type, account_uuid, scope, currency_id, amount}` with the optional `transaction_uuid`,
  `reference_type` and `reference_id`.
- A repeated `operation_id` changes nothing and answers the balances of now, so a request whose answer was lost can be
  sent again with the same id. The server knows an id for 24 hours.

### `POST /api/economy/market`

| `action` | Fields | Answer |
|---|---|---|
| `save_item` | `market_name`, `item_index`, `metadata`, `buy_price`, `sell_price`, `currency`, `amount` | `{success: true}`; replaces the item at that index |
| `get_item` | `market_name`, `item_index` | `{item}`, `null` when there is none |
| `get_items` | `market_name` | `{items}`, by index |
| `list_markets` | | `{markets}`, by name |
| `delete_item` | `market_name`, `item_index` | `{success}`: whether there was one to delete |

### `POST /api/economy/slayerrewards`

| `action` | Fields | Answer |
|---|---|---|
| `log_kill` | `player_uuid`, `mob_type`, and optional `world`, `x`, `y`, `z` | `{success: true}` |
| `log_reward` | `player_uuid`, `mob_type`, `currency`, `amount` | `{success: true}` |
| `get_kills` | `player_uuid`, `limit` (1 to 1000, default 50) | `{kills}`, newest first. An entry is kept for 90 days |
| `get_rewards` | `player_uuid`, `limit` (1 to 1000, default 50) | `{rewards}`, newest first. The same |

## MCAgents

Under `/api/mcagents`, with snake_case fields. A lookup that finds nothing is `404`, which the plugin reads as "none".
Here `account_type` has up to 50 characters and `account_uuid` up to 64, in any form.

| Method | Path | Body or query | Answer |
|---|---|---|---|
| `POST` | `/platforms` | `{display_name, url}` | The platform. An existing one of that name is answered as it is, because every server asks for `openrouter` when it starts |
| `GET` | `/platforms` | | `[platform]` |
| `GET` | `/platforms/{id}` | | `{id, display_name, url, created_at, updated_at}` |
| `POST` | `/models` | `{platform_id, model_id}` | The model, registered once |
| `GET` | `/models` | `?platform_id` | `[model]` |
| `GET` | `/models/find` | `?platform_id&model_id` | The model |
| `DELETE` | `/models` | `?platform_id&model_id` | `204`, also for every account that chose it; `409 model_in_use` while a saved conversation names it, `404 model_not_found` |
| `POST` | `/accounts` | `{account_type, account_uuid, platform_id, token}` | The account; a second save replaces the token |
| `GET` | `/accounts` | `?account_type&account_uuid&platform_id` | The account |
| `DELETE` | `/accounts` | `?account_type&account_uuid&platform_id?` | `204`; the key of that account for the platform, or for every platform when none is named |
| `POST` | `/sessions` | `{account_type, account_uuid, platform_id, model_id}` | `204`; the one active model of the account |
| `GET` | `/sessions` | `?account_type&account_uuid` | The session |
| `POST` | `/modes` | `{account_type, account_uuid, agent_mode}` with `agentic`, `filter` or `manual` | `204`; how often the account is asked before an AI tool runs |
| `GET` | `/modes` | `?account_type&account_uuid` | `{account_type, account_uuid, agent_mode, created_at, updated_at}`; `404 mode_not_found` |
| `POST` | `/limits` | `{account_type, account_uuid, limit_name, amount}` with `slaves` or `iterations`, and an amount from 0 to 2147483647 | `204`; how many slave agents and rounds the account allows, where the highest amount means no limit |
| `GET` | `/limits` | `?account_type&account_uuid` | A list of `{limit_name, amount}`, empty when the account chose none |
| `POST` | `/logs` | `{account_type, account_uuid, platform_id, model_id, chat_history, token_total_usage}` | `201` and the log with its numeric `id` |
| `GET` | `/logs` | `?account_type&account_uuid&limit` | Newest first; `limit` 1 to 500, default 20 |
| `POST` | `/prompts` | `{account_type, account_uuid, prompt_id, prompt, tools}` | The stored prompt; an id that exists is left as it is |
| `GET` | `/prompts/find` | `?account_type&account_uuid&prompt_id` | The prompt |
| `GET` | `/prompts` | `?account_type&account_uuid` | By `prompt_id` |
| `PUT` | `/prompts/tools` | `{account_type, account_uuid, prompt_id, tools}` | The prompt |
| `PUT` | `/prompts` | `{account_type, account_uuid, prompt_id, prompt, tools}` | The changed prompt; `404 prompt_not_found` |
| `DELETE` | `/prompts` | `?account_type&account_uuid&prompt_id` | `204` |

MCAgents encrypts a `token` with its own secret before it sends it, so the server never holds a usable AI key.

## MCMembership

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

## MCAgentsChat

Under `/api/mcagents-chat`. An open chat session follows a player from one game server to the next. The id is the UUID
of the player, or of the server for its console.

| Method | Path | Body | Answer |
|---|---|---|---|
| `GET` | `/sessions/{id}` | | `{session_id, plugin, model_id, turns: [{role, content}], total_tokens, updated_at}`; `404 session_not_found` |
| `PUT` | `/sessions/{id}` | `{plugin, model_id?, turns?, total_tokens?}` where `plugin` names the plugin whose tools the AI gets, `role` is `user` or `assistant`, and at most 2000 turns | `204`; replaces the session |
| `DELETE` | `/sessions/{id}` | | `204` |

## MCPackage

Under `/api/mcpackage`. What MCPackage installed on each game server. A server is the UUID MCPackage made once in its
data folder. The project id is in the body or the query and not in the path, because on GitHub it is `owner/repo`.

| Method | Path | Body or query | Answer |
|---|---|---|---|
| `GET` | `/servers/{server_id}/packages` | `?platform` optional | `{packages: [{platform, project_id, version_id, version, file_name, installed_at}]}` |
| `PUT` | `/servers/{server_id}/packages` | one record; only `platform` and `project_id` are required | `204`; replaces the record of that platform and project |
| `DELETE` | `/servers/{server_id}/packages` | `?platform&project_id`, both required | `204`, also when no such record exists |

## MCLog

Under `/api/mclog`. One log for the whole network. A search ranks the newest 5000 entries that were embedded with the same
model by cosine similarity. Model names are stored in lower case.

| Method | Path | Body or query | Answer |
|---|---|---|---|
| `POST` | `/logs` | `{contents}`, at most 100000 characters | `201 {id, contents, created_at}` |
| `GET` | `/logs` | `?limit` (1 to 500, default 20) | `{logs}`, newest first |
| `GET` | `/logs/count` | | `{count}` |
| `PUT` | `/logs/{id}/embeddings` | `{model_name, embedding}`, a list of 1 to 8192 numbers | `204`; `404 log_not_found` |
| `POST` | `/logs/search` | `{model_name, embedding, limit?}` with `limit` 1 to 100, default 10 | `{matches: [{id, contents, created_at, similarity}]}`, best first |
| `POST` | `/logs/prune` | `{before}`, in milliseconds since 1970 | `{deleted}`: how many older entries were deleted |

## MCStory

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

## MCMultiverse and MCRealm

Under `/api/mcmultiverse` and `/api/mcrealm`. A network runs one of the two plugins. MCMultiverse keeps the inventory,
the ender chest and the equipment of an account the same in every world. MCRealm keeps them for each realm, so nothing
crosses from one realm to another. `contents` is Base64 of at most 16000000 characters, stored as given.

Routes on both prefixes:

| Method | Path | Body | Answer |
|---|---|---|---|
| `PUT` | `/accounts/{type}/{uuid}` | | `201 {account}` when created with one inventory page, one ender chest page and one personal world, `200` when present |
| `GET` | `/accounts/{type}/{uuid}` | | `{account}` with `inventory_page_limit`, `enderchest_page_limit` and `personal_world_limit`; `404 account_not_found` |
| `PATCH` | `/accounts/{type}/{uuid}/property` | `{inventory_page_limit?, enderchest_page_limit?, personal_world_limit?}`, 1 to 1000, and 0 to 1000 for the worlds | `{account}`; `404 account_not_found` |
| `POST` | `/accounts/{type}/{uuid}/personal-worlds` | `{add}`, 1 to 1000 | `{account}`. Raises `personal_world_limit`, at most to 1000. Two calls at once both count. Creates the account when it is missing |
| `POST` | `/accounts/{type}/{uuid}/session` | `{server_id, stale_seconds?, renew?}` (1 to 3600, default 30) | `{session}` when free, held by this server, or older than `stale_seconds`; `409 session_held` with `held_by` and `locked_at` otherwise. With `renew: true` it only refreshes an own lock, or `409 session_lost` |
| `DELETE` | `/accounts/{type}/{uuid}/session` | `{server_id}` | `{released}`; only the holder releases |
| `GET` / `PUT` / `DELETE` | `/accounts/{type}/{uuid}/membership` | `PUT`: `{membership_type, expires_at?}` (ISO 8601 with an offset, `null` for never) | `{membership}` with `active`; `PUT` creates the account; `GET` is `404 membership_not_found` when none; `DELETE` answers `{cleared}` |
| `GET` | `/account-names?account_type={type}&name={text}&limit={n}` | | `{accounts: [{account_type, account_uuid, name}]}` by name, whose name contains the text. `limit` is 1 to 100, default 100 |
| `GET` | `/account-names/{type}/{name}` | | `{account}` with this exact name; `404 name_not_found` |
| `GET` / `PUT` / `DELETE` | `/accounts/{type}/{uuid}/name` | `PUT`: `{name}` | `{name}`; `PUT` creates the account and answers `409 name_taken` when another account of the type has the name; `GET` is `404 name_not_found` when none; `DELETE` answers `{cleared}` |
| `DELETE` | `/accounts/{type}/{uuid}` | `{server_id, heir?: {account_type, account_uuid}, sent?: [parcel]}` | `{deleted: true}`: its pages, equipment, limits, membership, name and session are gone. The server must hold the session, or `409 session_lost`. In the same transaction `sent` stores its items as [parcels](#items-on-their-way), and parcels it did not get yet go to the `heir`. The account itself stays, because worlds and other plugins may name it |
| `GET` | `/worlds` | | `{worlds}` by name |
| `GET` | `/worlds/by-name/{name}` | | `{world}`; `404 world_not_found` |
| `GET` / `PUT` | `/worlds/{world_id}` | `PUT`: `{world_name, environment?, account_type?, account_uuid?}` with `environment` `normal`, `nether`, `the_end` or `void`, a world without terrain | `{world}` with `status` (`open` or `closed`) and `drop_on_death`; `409 world_name_taken`. A world is never deleted |
| `POST` | `/worlds/{world_id}/open`, `/worlds/{world_id}/close` | | `{world}`; `404 world_not_found`. Closing keeps every row |
| `PUT` | `/worlds/{world_id}/drop-on-death` | `{drop_on_death}`, `true` or `false` | `{world}`; `404 world_not_found`. A new world has `false`, and a `PUT` of the world keeps what is set |
| `GET` / `PUT` / `POST` / `DELETE` | `/worlds/{world_id}/access/rules` | `PUT`: `{rules: [rule]}` replaces all, and a rule sent twice is stored once; `POST` / `DELETE`: one rule | `{rules}`; `POST` answers `201` with `added: true` or `200` with `added: false`; `DELETE` answers `removed` |
| `GET` | `/world-access-rules` | | `{access_rules}`: the rules of every world, each with the id of its world as `place_id` |
| `GET` | `/worlds/{world_id}/access/{type}/{uuid}` | | `{access}`: `{allowed: true, via}` or `{allowed: false, reason, required_membership}` |
| `GET` / `PUT` / `DELETE` | `/worlds/{world_id}/chests/{x}/{y}/{z}` | `PUT`: `{contents, server_id?}`, `DELETE`: `{server_id?}` | `{chest}`, one chest block; `404 chest_not_found` or `world_not_found`. `DELETE` answers `{deleted}`. Only the server that has the world writes, see below |

The `world_name` of `/worlds` is the folder of the world. It has at most 255 characters. Under `/api/mcmultiverse` it is
one name of letters, digits, `_` and `-`, with single dots between them. Under `/api/mcrealm` it may also be a path of
such names, as `realms/season/main/farm`. In a path of `by-name`, write a slash as `%2F`. Names that differ only in case
are the same name, for worlds, realms and universes.

Only the server that has a world writes its chests. The lock is checked and held in the transaction of the write, so a
server that lost the world and comes back cannot write what it still had. Under `/api/mcmultiverse` `server_id` must
hold the session of the account with the type `world` and the id of the world, or the answer is `409 session_lost`.
Under `/api/mcrealm` it must be named by the lease of the world, or the answer is `409 world_leased_elsewhere`. There a
server without [instances](#instances) leaves `server_id` out, and writes while no instance has the world.

An account is always addressed by its type and its id. Its name only helps to find it, and is unique inside its type.
A name has 1 to 32 characters: for a `player` the Minecraft name in lowercase, for every other type `a-z` and `0-9` with
single hyphens between them. A player takes a name from the player who had it before.

A rule is `{rule: "require", membership_type}`, or `{rule: "allow", account_type, account_uuid}`, or the same with
`"deny"`. The check goes in this order:

1. A closed world refuses everybody: `closed`.
2. A `deny` for the account refuses it: `denied`.
3. An `allow` for the account lets it in: `allowed`.
4. Without any `require`, the world is open to all: `open`.
5. The active membership of the account must be one of the required types: `membership`, or `membership_required`.

An account has one membership type, with an optional end. After the end it reads `active: false` and counts as none.

Page routes, under `/api/mcmultiverse/accounts/{type}/{uuid}` and
`/api/mcrealm/realms/{realm_id}/accounts/{type}/{uuid}`:

| Method | Path | Body | Answer |
|---|---|---|---|
| `GET` | `/inventory`, `/enderchest` | | `{pages}` by page number |
| `GET` / `PUT` | `/inventory/{page}`, `/enderchest/{page}` | `PUT`: `{contents, session}`; page 1 to 1000 | `{page}`; `404 page_not_found` |
| `GET` / `PUT` | `/equipment` | `PUT`: `{contents, session}` | `{equipment}`; `404 equipment_not_found` |
| `PUT` | `/snapshot` | `{inventory: [{page_number, contents}], equipment, enderchest: [...], sent: [parcel], received: [id], session}` | `{saved: true}`; every write and the release in one transaction. For `sent` and `received` see [items on their way](#items-on-their-way) |
| `GET` | `/item-parcels` | | `{item_parcels: [{id, contents}]}`, the oldest 20 parcels the account did not get yet |

Every write names its `session`: `{server_id, release?}`. The server must hold the session of the account, or the answer
is `409 session_lost` and nothing is written. `release: true` ends the session with the write. So a game server that
stalled and lost a player cannot write old items over new ones. `server_id` is a UUID the game server makes at each
start. Something that changes the pages of an account that is offline takes the session first.
Under `/api/mcrealm` an unknown realm is `404 realm_not_found`.

### Items on their way

Items that leave an account travel in a parcel. The snapshot that empties the page stores the parcel in the same
transaction, so after a crash the items are in one of the two places and never in both or in none. A parcel is
`{id, contents}` with a UUID the game server makes, and where it goes:

- `account: {account_type, account_uuid}`, an account that gets the items. Under `/api/mcrealm` also `realm_id`, the
  realm the items are in. The server of that account reads `/item-parcels`, puts the items into the pages, and saves
  them with the ids in `received`.
- `world_id`, `x`, `y`, `z`, a block where the items fall.

| Method | Path | Body | Answer |
|---|---|---|---|
| `POST` | `/item-parcels/claim` | `{claimed_by, server_id?, world_ids, known?}` | `{item_parcels: [{id, world_id, x, y, z, contents}]}`, at most 20 parcels that this server alone drops now |
| `POST` | `/item-parcels/finish` | `{claimed_by, ids}` | `{finished: true}`; the parcels are on the ground and the world is saved |
| `GET` | `/item-parcels/claimed` | | `{item_parcels: [{id, world_id, x, y, z, claimed_by, claimed_at}]}`, what was claimed and not finished |

`claimed_by` is the UUID a game server makes at each start. `server_id` is the one the chests of the world ask for, and
a world the server does not have gives nothing. A claim answers a parcel again to the server that has it, because the
first answer may be lost, so the server names the parcels it knows in `known`. A list has at most 5000 ids.

The database cannot know whether items that were claimed reached the ground when the game server crashed. Such a parcel
stays in `/item-parcels/claimed` with its items, and nothing drops it again on its own. An owner who sees that the items
are gone sets `claimed_by` of the row to `null`. The row of a finished parcel has no items, and is deleted after 30
days. Until then the same request sent twice brings no items back.

MCRealm only:

| Method | Path | Body | Answer |
|---|---|---|---|
| `GET` | `/realm-types` | | `{realm_types}` |
| `PUT` | `/realm-types/{code}` | `{display_name}` | `{realm_type}`, created or renamed |
| `GET` | `/realms` | | `{realms}` by name, each with the code of its type as `realm_type` |
| `GET` | `/accounts/{type}/{uuid}/realms` | | `{realm_ids}`: every realm where the account has pages or equipment |
| `POST` | `/realms` | `{id?, realm_type, realm_name, display_name, account_type?, account_uuid?}` | `201 {realm}`; `404 realm_type_not_found`; `409 realm_name_taken` or `realm_exists` |
| `GET` / `PATCH` | `/realms/{realm_id}` | `PATCH`: `{realm_name?, display_name?}` | `{realm}` with `status` (`open` or `closed`). A realm is never deleted |
| `POST` | `/realms/{realm_id}/open`, `/realms/{realm_id}/close` | | `{realm}`; `404 realm_not_found`. Closing keeps every page |
| `GET` / `PUT` / `POST` / `DELETE` | `/realms/{realm_id}/access/rules` | as for worlds | `{rules}` |
| `GET` | `/realm-access-rules` | | `{access_rules}`: the rules of every realm, each with the id of its realm as `place_id` |
| `GET` | `/realms/{realm_id}/access/{type}/{uuid}` | | `{access}`, decided as for worlds by the status and rules of the realm |
| `GET` | `/universes` | | `{universes}` of every realm, each with `realm_id` and `universe_name` |
| `POST` | `/realms/{realm_id}/universes` | `{id?, universe_name}` | `201 {universe}`; `404 realm_not_found`; `409 universe_name_taken` or `universe_exists` |
| `DELETE` | `/realms/{realm_id}/universes/{universe_id}` | | `204`; `404 universe_not_found`; `409 universe_not_empty` while a world is in it, `409 universe_is_main` for `main` |
| `PUT` | `/universes/{universe_id}/worlds/{world_id}` | `{world_name}`, one folder name of at most 64 characters | `204`; a world sits in one universe, so `PUT` moves it. `404 universe_not_found` or `world_not_found`; `409 world_name_taken` |
| `GET` | `/universe-worlds` | | `{worlds}`, every world that is in a universe: `{world_id, universe_id, realm_id, world_name}` |
| `GET` | `/worlds/{world_id}/universe` | | `{universe, world_name}`; `404 world_not_in_universe` |
| `GET` | `/worlds/{world_id}/realm` | | `{realm}` of the universe of the world; `404 world_not_in_realm` |

A realm holds universes, and a universe holds worlds. A new realm has the universe `main`. `world_name` in a universe is
the name players use, so two universes may each have a `farm`. `world_name` of `/worlds` is the folder on the disk, and
no two worlds of the network share it.

The name of a realm or a universe has 1 to 64 letters, digits, `_` and `-`, and starts with a letter or a digit.

The access of a realm and of a world are checked on their own. MCRealm asks for both.

### Instances

Only under `/api/mcrealm`. A network can run MCRealm on many game servers. Each world is loaded by one instance at a
time. A player whose world is loaded elsewhere is sent there with a ticket that works once.

| Method | Path | Body | Answer |
|---|---|---|---|
| `GET` | `/instances` | | `{instances}` by name, each with `loaded_worlds` and `alive` (a heartbeat within 30 seconds) |
| `PUT` | `/instances/{server_id}` | `{name, host, port, max_worlds}`: the address players are transferred to | `{instance}`; also counts as a heartbeat |
| `POST` | `/instances/{server_id}/heartbeat` | | `{heartbeat_at}`; `404 instance_not_found` |
| `DELETE` | `/instances/{server_id}` | | `{deregistered}`; releases its leases and tickets |
| `POST` | `/worlds/{world_id}/lease` | `{server_id, ttl_seconds?}` (5 to 600, default 30) | `{lease}`, taken or renewed; `409 lease_held` with `holder` (`server_id`, `host`, `port`), `409 instance_full`, `404 instance_not_found` or `world_not_found` |
| `PUT` | `/worlds/{world_id}/lease` | `{server_id, ttl_seconds?}` (5 to 600, default 30) | `{lease}`, renewed, also when it expired; `409 lease_not_held` when another instance had the world since, or the lease was released |
| `DELETE` | `/worlds/{world_id}/lease` | `{server_id}` | `{released}`; only the holder releases |
| `GET` | `/worlds/{world_id}/placement` | | `{placement}`: `{state: "loaded", server_id, host, port, expires_at}`, or `{state: "unloaded", suggested}` with the alive instance with room and the fewest worlds, or null |
| `POST` | `/transfers` | `{account_type, account_uuid, world_id, target_server_id}` | `201 {transfer: {ticket, expires_at}}`, valid 30 seconds |
| `POST` | `/transfers/consume` | `{ticket, server_id}` | `{transfer: {account_type, account_uuid, world_id}}` once, on the target instance; `404 ticket_invalid` otherwise |

A lease passes to another instance only when it ended or its holder sent no heartbeat for 30 seconds. So an instance
renews its leases with each heartbeat, with `PUT`. After `409 lease_not_held` its copy of the world may be old, so it
must not store it.

### World Bundles

Only under `/api/mcrealm`. A bundle is the zipped folder of a world. An instance uploads it when it unloads the world,
and the next one downloads it before it loads the world.

| Method | Path | Body | Answer |
|---|---|---|---|
| `GET` | `/worlds/{world_id}/bundle/info` | | `{bundle}` with `size_bytes`, `sha256`, `uploaded_by`, `updated_at`; `404 bundle_not_found` |
| `GET` | `/worlds/{world_id}/bundle` | | the zip, with `x-mcc-content-sha256` |
| `PUT` | `/worlds/{world_id}/bundle/{server_id}` | the zip as `application/zip`, with `x-mcc-content-sha256` | `{bundle}`; `409 lease_not_held` unless `serverId` holds the lease; `400 checksum_mismatch`; `413 bundle_too_large` past `MCCENTRAL_WORLD_BUNDLE_MAX_MB` |

`x-mcc-content-sha256` is the SHA-256 of the zip in lower case hex, or the answer is `400 content_sha256_required`. A
signed upload uses it as its body hash. The server never unpacks a bundle.

### Events, Visits and Metrics

Under `/api/mcmultiverse/activity` and `/api/mcrealm/activity`. The plugins write here what happens on their servers and
calculate their reports from it. Times are milliseconds since 1970. An event, a stay and a sample have a UUID that the
plugin makes, so a batch that is sent again changes nothing. Under `/api/mcmultiverse` a row with a realm or a universe
is refused, because MCMultiverse has none.

| Method | Path | Body | Answer |
|---|---|---|---|
| `POST` | `/record` | `{server_id, events?, stays?, samples?}`, at most 1000 rows of each | `{recorded}`. All or nothing. `403 server_not_yours` |
| `POST` | `/session` | `{player_id, server_id, gap_millis}`, at most an hour | `{session_id}`: the session a player who joins goes on with, or `null` for a new one. The clock of this server decides |
| `POST` | `/recover` | `{server_id, instance_id, stale_millis}`, at least 60000 | `{closed}`: stays of an earlier run of this server, and stays nobody reported for that long, end when they were last seen, marked as estimated |
| `POST` | `/events` | `{audit, from, to, event_type?, player_id?, server_id?, realm_id?, universe_id?, world_id?, before?, limit}`, at most 500 | `{events}`, newest first |
| `POST` | `/stays` | `{from, to, player_id?, scope?, after?, limit}`, at most 5000 | `{stays}` that overlap the range, by the time they began |
| `POST` | `/samples` | `{from, to, server_id?, after?, limit}`, at most 5000 | `{samples}`, oldest first |
| `POST` | `/new-players` | `{from, to}` | `{scopes: [{scope_kind, scope_id, players}]}`: who was there for the first time |
| `POST` | `/cohort` | `{from, to, after?, limit}` | `{players}` who were on the network for the first time |
| `POST` | `/first-seen` | `{player_id}` | `{first_seen}` or `null` |
| `PUT` | `/periods` | `{periods: [{kind, zone, scope_kind, scope_id?, from, to, calculated_at, report}]}` | `{saved}`; replaces the report of the same period |
| `POST` | `/periods` | `{kind, zone, scope?, from, to, limit}` | `{reports}` of the periods that begin in the range |
| `PUT` | `/server-types` | `{server_id, server_type, since_at}` | `{server_type}`. A row is added only when the server ran something else before. `403 server_not_yours` |
| `POST` | `/server-types` | `{limit}`, at most 5000 | `{servers: [{server_id, since_at, server_type}]}`, newest first |
| `POST` | `/work/claim` | `{holder, lease_millis}` | `{work: {now, done_at, earliest_changed}}`, or `null` while another server calculates |
| `POST` | `/work/finish` | `{holder, done_at}` | `{finished}` |
| `POST` | `/prune` | `{data, before, limit}`, `data` is `events`, `audit`, `stays`, `samples` or `periods` | `{deleted}`, at most `limit` |
| `GET` | `/health` | | `{parcels, oldest_parcel_millis, stays_since}` |

- An event is `{id, event_type, event_version, category, severity, source, occurred_at, network_id, plugin_version,
  instance_id, realm_id?, universe_id?, world_id?, player_id?, session_id?, correlation_id?, attributes?, schema_version}`.
  `category` is `activity`, `operation`, `integrity` or `audit`. `attributes` holds at most 32 texts of 500 characters.
- A stay is one player in one world: `{id, session_id, player_id, instance_id, realm_id?, universe_id?, world_id?,
  entered_at, seen_at, is_open, end_reason?, is_estimated}`. It is sent again while it goes on. An older state never
  replaces a newer one. No stay is longer than a day, the plugin starts a new one then.
- A sample is `{id, instance_id, world_id?, taken_at, metrics}`, where `metrics` holds at most 32 numbers.
- A `scope` is `{kind, id}` with the kind `network` (without an id), `server`, `world`, `realm` or `universe`.
- A `server_type` is any text of 1 to 64 characters, such as `Paper`, so new server software needs no new version here.
- `before` and `after` are `{at, id}` of the last row of the page before.
- An issued key owns every `server_id` it writes for first, until it is revoked. Another key that names that server gets
  `403 server_not_yours`. The master key may name every server.
- A field that this server does not know is left out, so a newer plugin can still write.

## MCPass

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

## MCBackpack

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

## MCAchievement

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

## MCParty

Under `/api/mcparty`, with camelCase fields. Every id is a UUID.

| Method | Path | Body | Answer |
|---|---|---|---|
| `GET` | `/parties?player=`, `?name=` or `?search=&limit=` | | `{parties: [{id, name, leader, members: [{player, name}]}]}`, by name |
| `POST` | `/parties` | `{id, name, leader: {player, name}}` | `done`, `name_taken` or `in_party` |
| `PUT` | `/parties/{id}/name` | `{leader, name}` | `done`, `name_taken` or `changed` |
| `PUT` | `/parties/{id}/members/{player}` | `{name, maxMembers}` | `done`, `in_party`, `full` or `changed` |
| `DELETE` | `/parties/{id}/members/{player}` | | `done` or `changed`. The leader stays |
| `PUT` | `/parties/{id}/leader` | `{leader, member}` | `done` or `changed`. Only a member becomes the leader |
| `DELETE` | `/parties/{id}` | `{leader}` | `done` or `changed`. The name is free at once |
| `PUT` | `/players/{player}` | `{name}` | `204`; the name of a member changed |
| `POST` | `/returns` | `{heirs: [player]}` | `{returns: [{party, heir}]}`, disbanded parties whose items wait for these players |
| `DELETE` | `/returns/{id}` | | `204`; the heir has every item |

A change answers `{outcome}` with `200`, also when a rule refused it, and then nothing is stored. `leader` in a body is who
the caller thinks leads the party. When that is wrong, or the party is gone, the outcome is `changed`. A party name has 1 to
32 characters: `a-z`, `0-9` and single `-` between them. A player is in one party at a time. The items of a party are stored
by MCMultiverse or MCRealm under the account type `party` and the id of the party.

## MCQuest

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

## MCLibs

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

## Central Brain

Under `/api/mcagents`, with the scope `mcagents`. The tool `ask_global` of MCAgents asks an agent that runs on this
server, for what one game server cannot know. That agent has two tools:

| Tool | What it does |
|---|---|
| `search_knowledge` | Ranks the knowledge pages below by their closeness to the question, and with `include_logs` the log of [MCLog](#mclog) too |
| `web_search` | Asks the model again with the web search of OpenRouter, and keeps the pages it names |

**The key of the caller pays.** Every call to the AI API uses the `token` of the request. The server never stores it.

| Method | Path | Body | Answer |
|---|---|---|---|
| `POST` | `/api/mcagents/ask_global` | `{question, token, model?, api_url?, include_logs?}` | `{answer, sources: [{type, title, ref}], model, steps, total_tokens}` |
| `POST` | `/api/mcagents/knowledge` | `{title, content, source?, token, api_url?}` | `201` and the page; embedded once with the key of the caller |
| `GET` | `/api/mcagents/knowledge` | `?limit` (1 to 500, default 50) | `{knowledge}`, newest first |
| `DELETE` | `/api/mcagents/knowledge/{id}` | | `204` |

The log holds what players wrote, so it is read only when `include_logs` is `true` **and** the key has the scope
`mclog`. Without the scope the field does nothing. One round runs at most 4 tool calls, and an answer of the AI API has
at most 8 MB.

`model` and the number of rounds have defaults in [Environment Variables](../environments/env.md#central-plugin-api).
`api_url` names another OpenAI-compatible API for the key. Unless it is `CENTRAL_OPENROUTER_URL`, it must be `https` on
a public address, or the answer is `400 unsafe_api_url`. A redirect of the API is refused. A failure of the API is
`502 ai_api_failed` with its reason.
