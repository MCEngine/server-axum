# Central Plugin API

[← Back to README](../../README.md)

The routes the Minecraft plugins call when their `config.yml` says

```yaml
database:
  type: "central"
central_server:
  url: "https://api.server.com"   # this service, no trailing slash
  token: ""                       # this service's MCCENTRAL_SERVER_API_KEY
  timeout_seconds: 120
```

They are a second API beside the [MCPluginManager contract](api-contract.md), with its own
credential and its own paths. Nothing here touches an account, a product or a fleet server.

## Turning it on

Set `MCCENTRAL_SERVER_API_KEY` (at least 16 characters) — see [Environment Variables](../environments/env.md).
**Unset, none of these routes exist**: they answer `404 route_not_found` like any unknown path,
because a network's economy and inventories are not something to serve without a credential.

Every request carries one of two credentials in `Authorization`:

- `Bearer <MCCENTRAL_SERVER_API_KEY>`, the master key, opens every route family. Every plugin
  that predates issued keys sends this. The comparison is constant-time.
- `MCC-MLDSA65 key=<id>,ts=<unix ms>,nonce=<base64url>,sig=<base64url>`, a post-quantum
  signature made with an issued key, opens that key's scopes.

A missing, wrong, revoked, replayed or stale credential is `401 invalid_server_token`.
`GET /health` stays unauthenticated, and the plugins call it on start to check the server is
reachable.

### Issued keys are post-quantum

An issued key is an ML-DSA-65 key pair (FIPS 204, the NIST post-quantum signature standard).
The operator stores one string, `mcc_<id>.<seed>`, where the seed is the 32 random bytes the
whole key pair is derived from. This server keeps only the public key, so neither its database
nor a captured request holds anything that can sign.

```sh
npm run central-key -- create lobby-1 mcrealm,mcmultiverse   # prints the key once
npm run central-key -- list
npm run central-key -- revoke lobby-1
```

For each request the game server signs these lines, joined by `\n`, with ML-DSA-65 (pure mode,
empty context):

```
MCC-MLDSA65-v1
<METHOD, upper case>
<path and query exactly as sent, for example /api/mcrealm/worlds>
<ts, milliseconds since the epoch>
<nonce, 16 to 64 base64url characters, new for every request>
<SHA-256 of the raw body bytes, lower-case hex; of zero bytes when there is no body>
```

The server refuses a timestamp more than 60 seconds from its own clock and a nonce it has
already seen for that key, so a captured request cannot be sent again. A proxy in front of this
server must not rewrite the path, or the signature no longer matches.

A key is scoped to route families: `identity` (`/v1`), `economy`, `mcagents`, `mcmembership`,
`mcagents-chat`, `mcpackage`, `mclog`, `mcstory`, `mcmultiverse`, `mcrealm`, or `*` for every
family. A key used outside its scopes gets `403 scope_denied`.

### Limits and bodies

Each caller may send `MCCENTRAL_RATE_LIMIT_PER_MINUTE` requests a minute across every family;
past it the answer is `429 rate_limited` with `Retry-After`. Bodies on `/api/mcmultiverse` and
`/api/mcrealm` are strict: a field the route does not name is `400 validation_failed`.

## Paths are the plugins', not this service's

Several plugins shipped their central clients before this server served them, so each family
is mounted at the prefix its released client already calls, rather than under `/api/v1`:

| Plugin | Prefix | Style |
|---|---|---|
| MCIdentity, MCIdentitySkills, MCIdentityRune, MCIdentityCosmetic | `/v1` | REST, camelCase fields |
| MCEconomy, Market, SlayerRewards | `/api/economy` | One `POST` per plugin, the operation named by `action`, snake_case fields |
| MCAgents | `/api/mcagents` | REST, snake_case fields, keys in the query string on reads |
| MCMembership | `/api/mcmembership` | REST, snake_case |
| MCAgentsChat | `/api/mcagents-chat` | REST, snake_case |
| MCPackage | `/api/mcpackage` | REST, snake_case |
| MCLog | `/api/mclog` | REST, snake_case |
| MCStory | `/api/mcstory` | REST, snake_case |

Errors use the [same envelope](api-contract.md#errors) as the rest of the service. A schema
rejection is `400 validation_failed` with the failing fields.

## MCIdentity family — `/v1`

Since MCIdentity 5.0.0 a player has one character, keyed by the player UUID, and wears one
profession at a time. Every `:uuid` below is a player UUID, including the add-on routes that
keep their `/v1/identities/:uuid/...` paths. Reads answer `404` when there is nothing to read;
the client turns that into its neutral value (empty, zero). Writes answer `204` unless noted.

| Method | Path | Body | Answer |
|---|---|---|---|
| `POST` | `/v1/professions` | `{systemCode, displayName}` | `204`. A code already registered keeps its first name. |
| `GET` | `/v1/professions` | | `[{systemCode, displayName}]` |
| `POST` | `/v1/players` | `{playerUuid, stats: {statPoints, …nine}}` | `201` when created, `200` when the player already exists (kept unchanged) |
| `GET` | `/v1/players/:uuid/stats` | | `{statPoints, energy, health, food, strength, defense, wisdom, luck, agility, resilience}` |
| `PUT` | `/v1/players/:uuid/stats` | all ten | `404 player_not_found` for a player never created |
| `GET` | `/v1/players/:uuid/stats/:key` | | `{value}`; an unknown key is `400 unknown_stat` |
| `POST` | `/v1/players/:uuid/stats/:key/add` | `{amount}` | Added in one statement, so concurrent adds all land |
| `GET` | `/v1/players/:uuid/profession` | | `{professionCode}`; `404 profession_not_worn` |
| `PUT` | `/v1/players/:uuid/profession` | `{professionCode}` | `422 unknown_profession` when the code is not registered |
| `GET` | `/v1/players/:uuid/professions/:code/progress` | | `{level, exp}`; `404 progress_not_found` when never worn |
| `PUT` | `/v1/players/:uuid/professions/:code/progress` | `{level, exp}` | Creates or replaces |
| `POST` | `/v1/profession-logs` | `{playerUuid, professionCode, actionType}` | |
| `POST` | `/v1/skills`, `/v1/runes` | `{systemCode, displayName, item}` | Registering again replaces the name and item |
| `GET` | `/v1/skills`, `/v1/runes` | | `[{systemCode, displayName, item}]` |
| `GET` | `/v1/identities/:uuid/skills`, `…/runes` | | `{"<slot>": "<skillItem or runeCode>"}` |
| `PUT` | `/v1/identities/:uuid/skills/:slot` | `{skillItem}`, `null` clears | `skillItem` is the whole serialized item, limited only by the 1 MB request body |
| `PUT` | `/v1/identities/:uuid/runes/:slot` | `{runeCode}`, `null` clears | At most 255 characters |
| `GET` | `/v1/identities/:uuid/cosmetics` | | `{skin, aura}`, both `null` when nothing is saved |
| `PUT` | `/v1/identities/:uuid/cosmetics` | `{skin}` and/or `{aura}` | A field left out is kept; a field sent as `null` is cleared |

## MCEconomy, Market and SlayerRewards — `/api/economy`

One endpoint per plugin. The body names the operation in `action`; an action the server does
not know is `400 unknown_action`, with the known ones in `details.known`. Money is a Java `long`
and travels as a **string** both ways. A value a JavaScript number cannot hold exactly (past
2^53) is refused with `400` rather than rounded.

### `POST /api/economy` — MCEconomy

| `action` | Fields | Answer |
|---|---|---|
| `create_account` | `account_type`, `account_uuid` | `{account}`; an existing account is returned as it is |
| `get_account` | `account_type`, `account_uuid` | `{account}`, `null` when there is none |
| `create_currency` | `system_code`, `display_name`, `is_transferable` | `{currency}` with its numeric `id`; a known code has its name and flag updated |
| `get_currencies` | | `{currencies: [...]}` |
| `get_wallet` | `account_type`, `account_uuid`, `currency_id` | `{wallet}`, opened at `"0"` (with its account) the first time; `404 currency_not_found` |
| `set_wallet` | the same and `amount` | `{wallet}` |
| `insert_log` | `account_type`, `account_uuid`, `scope`, `currency_id`, `amount`, `transaction_uuid`, `reference_type`, `reference_id` | `{success: true}` |

### `POST /api/economy/market` — Market

| `action` | Fields | Answer |
|---|---|---|
| `save_item` | `market_name`, `item_index`, `metadata`, `buy_price`, `sell_price`, `currency`, `amount` | `{success: true}`; replaces the item at that index |
| `get_item` | `market_name`, `item_index` | `{item}`, `null` when there is none |
| `get_items` | `market_name` | `{items}`, by index |
| `list_markets` | | `{markets}`, by name |
| `delete_item` | `market_name`, `item_index` | `{success}`: whether there was one to delete |

### `POST /api/economy/slayerrewards` — SlayerRewards

| `action` | Fields | Answer |
|---|---|---|
| `log_kill` | `player_uuid`, `mob_type`, `world`, `x`, `y`, `z` | `{success: true}` |
| `log_reward` | `player_uuid`, `mob_type`, `currency`, `amount` | `{success: true}` |
| `get_kills` | `player_uuid`, `limit` (1–1000) | `{kills}`, newest first |
| `get_rewards` | `player_uuid`, `limit` (1–1000) | `{rewards}`, newest first |

## MCAgents — `/api/mcagents`

Rows come back as the plugin's own backends store them, snake_case. A lookup that finds nothing
is `404`, which the client reads as "none". An account is (`account_type`, `account_uuid`):
`player`, `guild` or `server` and an id of up to 64 characters.

| Method | Path | Body or query | Answer |
|---|---|---|---|
| `POST` | `/platforms` | `{display_name, url}` | The platform. **Find or create**: every server on a network asks for `openrouter` on start, and the second one gets the first one's row |
| `GET` | `/platforms` | | `[platform]` |
| `GET` | `/platforms/:id` | | `{id, display_name, url, created_at, updated_at}` |
| `POST` | `/models` | `{platform_id, model_id}` | The model, registered once |
| `GET` | `/models` | `?platform_id` | `[model]` |
| `GET` | `/models/find` | `?platform_id&model_id` | `{platform_id, model_id, …}` |
| `POST` | `/accounts` | `{account_type, account_uuid, platform_id, token}` | The account; a second save replaces the token |
| `GET` | `/accounts` | `?account_type&account_uuid&platform_id` | The account |
| `DELETE` | `/accounts` | `?account_type&account_uuid` | `204`; every platform's key for that account |
| `POST` | `/sessions` | `{account_type, account_uuid, platform_id, model_id}` | `204`; the account's one active model |
| `GET` | `/sessions` | `?account_type&account_uuid` | The session |
| `POST` | `/logs` | `{account_type, account_uuid, platform_id, model_id, chat_history, token_total_usage}` | `201` and the log with its numeric `id` |
| `GET` | `/logs` | `?account_type&account_uuid&limit` | Newest first; `limit` 1–500, default 20 |
| `POST` | `/prompts` | `{account_type, account_uuid, prompt_id, prompt, tools}` | The stored prompt; an id that exists is left as it is |
| `GET` | `/prompts/find` | `?account_type&account_uuid&prompt_id` | The prompt |
| `GET` | `/prompts` | `?account_type&account_uuid` | By `prompt_id` |
| `PUT` | `/prompts/tools` | `{account_type, account_uuid, prompt_id, tools}` | The prompt |
| `DELETE` | `/prompts` | `?account_type&account_uuid&prompt_id` | `204` |

**The `token` column is never a usable key.** MCAgents encrypts every stored key with its own
`token.secret` before it leaves the game server, so this table holds ciphertext only.

## MCMembership — `/api/mcmembership`

| Method | Path | Body or query | Answer |
|---|---|---|---|
| `PUT` | `/memberships` | `{account_type, account_uuid, type, ended_time}`; `null` never ends | `{membership}`; replaces one of the same type |
| `GET` | `/memberships/find` | `?account_type&account_uuid&type` | `{membership}` |
| `GET` | `/memberships` | `?account_type&account_uuid` | `{memberships}`, by type |
| `POST` | `/memberships/archive` | `{account_type, account_uuid, type}` | `{archived}`: whether there was one to move to the archive |

## MCAgentsChat — `/api/mcagents-chat`

An open chat session — its mode, model and the conversation so far — so it follows a player
from one game server to the next. The id is the player's UUID, or the server's for the console.

| Method | Path | Body | Answer |
|---|---|---|---|
| `GET` | `/sessions/:id` | | `{session_id, mode, model_id, turns: [{role, content}], total_tokens, updated_at}` |
| `PUT` | `/sessions/:id` | `{mode: "CHAT" or "ASK", model_id, turns, total_tokens}` | `204`; replaces the session |
| `DELETE` | `/sessions/:id` | | `204` |

## MCPackage — `/api/mcpackage`

What each game server has installed. A server is the UUID MCPackage generates once in its data
folder. The project id travels in the body or the query, never the path, because a GitHub
project is `owner/repo`.

| Method | Path | Body or query | Answer |
|---|---|---|---|
| `GET` | `/servers/:serverId/packages` | `?platform` optional | `{packages: [{platform, project_id, version_id, version, file_name, installed_at}]}` |
| `PUT` | `/servers/:serverId/packages` | one record | `204`; replaces the record of that platform and project |
| `DELETE` | `/servers/:serverId/packages` | `?platform&project_id`, both required | `204`, also when no such record exists; `/package uninstall` calls it |

## MCLog — `/api/mclog`

One log for the whole network, embedded for search. Model names are lower-cased before they are
stored. Search ranks every log embedded with the same model by cosine similarity.

| Method | Path | Body or query | Answer |
|---|---|---|---|
| `POST` | `/logs` | `{contents}` | `201 {id, contents, created_at}` |
| `GET` | `/logs` | `?limit` (1–500) | `{logs}`, newest first |
| `GET` | `/logs/count` | | `{count}` |
| `PUT` | `/logs/:id/embeddings` | `{model_name, embedding: [numbers]}` | `204`; `404 log_not_found` |
| `POST` | `/logs/search` | `{model_name, embedding, limit}` | `{matches: [{id, contents, created_at, similarity}]}`, best first |

## MCStory — `/api/mcstory`

The network's story archive: the lore MCStory's agent writes and the achievements it awards.
Both belong to an **account**, an `account_type` plus an `account_uuid`, as MCEconomy keys
wallets: `player` with the player UUID, `clan` with a clan UUID, or any type another plugin defines. A type is lower-case snake_case of at most 50
characters, and the same UUID under two types is two accounts.

A story's id is the UUID MCStory generated for it, so a story keeps one id wherever it was
written. The server stamps `created_at` and `awarded_at` from its own clock. An achievement key
is lower-case snake_case of at most 64 characters, and an account holds each key once.

| Method | Path | Body or query | Answer |
|---|---|---|---|
| `POST` | `/stories` | `{id, title, content, account_type, account_uuid, source}`; both account fields `null` is a story about the world, one without the other is `400` | `201 {story}`; `409 story_exists` when the id is held |
| `GET` | `/stories` | `?limit` (1–100, default 10) | `{stories}`, newest first |
| `GET` | `/stories/:id` | | `{story}`; `404 story_not_found` |
| `PUT` | `/stories/:id` | `{title, content, account_type, account_uuid, source}`, the same rules as `POST` | `{story}` with its id and `created_at` kept; `404 story_not_found` — an update never creates |
| `GET` | `/accounts/:accountType/:accountUuid/stories` | `?limit` | `{stories}` about that account, newest first |
| `PUT` | `/accounts/:accountType/:accountUuid/achievements/:key` | `{title, description, source}` | `201 {awarded: true, achievement}`; a repeat is `200 {awarded: false, achievement}` with the first award unchanged |
| `GET` | `/accounts/:accountType/:accountUuid/achievements` | | `{achievements}`, oldest first |

A malformed type answers `400 invalid_account_type`, a malformed UUID `400 invalid_uuid`.

## MCMultiverse and MCRealm — `/api/mcmultiverse` and `/api/mcrealm`

Two plugins, of which a network runs one. MCMultiverse keeps an account's inventory pages,
ender chest pages and equipment the same in every world; MCRealm keeps them per realm, so
nothing crosses realms. Both key an account by `account_type` (`player`, `clan`, `guild`, or a
type another plugin defines, lower-case snake_case up to 50 characters) and `account_uuid`.
Contents are Base64 strings the plugin writes; this server stores them as given. Both prefixes
accept JSON bodies up to 8 MB so a player's whole snapshot fits in one request.

Routes on both prefixes:

| Method | Path | Body | Answer |
|---|---|---|---|
| `PUT` | `/accounts/:accountType/:accountUuid` | | `201 {account}` when created with one inventory page and one ender chest page, `200` when present |
| `GET` | `/accounts/:accountType/:accountUuid` | | `{account}` with `inventory_page_limit` and `enderchest_page_limit`; `404 account_not_found` |
| `PATCH` | `/accounts/:accountType/:accountUuid/property` | `{inventory_page_limit?, enderchest_page_limit?}`, each 1 to 1000 | `{account}`; `404 account_not_found` |
| `POST` | `/accounts/:accountType/:accountUuid/session` | `{server_id, stale_seconds?}` (default 30) | `{session}` when free, already this server's, or older than `stale_seconds`; `409 session_held` with `held_by` and `locked_at` otherwise |
| `DELETE` | `/accounts/:accountType/:accountUuid/session` | `{server_id}` | `{released}`; only the holder releases |
| `GET` / `PUT` / `DELETE` | `/accounts/:accountType/:accountUuid/membership` | `PUT`: `{membership_type, expires_at?}` (ISO 8601 with offset, or null for never) | `{membership}` with `active`; `PUT` creates the account; `GET` is `404 membership_not_found` when none; `DELETE` answers `{cleared}` |
| `GET` | `/worlds` | | `{worlds}` by name |
| `GET` | `/worlds/by-name/:name` | | `{world}`; `404 world_not_found` |
| `GET` / `PUT` | `/worlds/:worldId` | `PUT`: `{world_name, environment?, account_type?, account_uuid?}` | `{world}` with `status` (`open` or `closed`); `409 world_name_taken`. A world is never deleted |
| `POST` | `/worlds/:worldId/open`, `/worlds/:worldId/close` | | `{world}`; `404 world_not_found`. Closing keeps every row |
| `GET` / `PUT` / `POST` / `DELETE` | `/worlds/:worldId/access/rules` | `PUT`: `{rules: [rule]}` replaces all; `POST` / `DELETE`: one rule | `{rules}`; `POST` answers `201` with `added: true` or `200` with `added: false`; `DELETE` answers `removed` |
| `GET` | `/worlds/:worldId/access/:accountType/:accountUuid` | | `{access}`: `{allowed: true, via}` or `{allowed: false, reason, required_membership}` |
| `GET` / `PUT` / `DELETE` | `/worlds/:worldId/chests/:x/:y/:z` | `PUT`: `{contents}` | `{chest}`, one chest block; `404 chest_not_found` or `world_not_found` |

A rule is `{rule: "require", membership_type}` or `{rule: "allow" | "deny", account_type,
account_uuid}`. The check refuses everyone while the world is `closed` (`reason: closed`); a
deny entry for the account refuses it (`denied`); an allow entry admits it (`via: allowed`);
with no `require` rule the world is open to all (`via: open`); otherwise the account's active
membership must be one of the required types (`via: membership`, or `membership_required`).
Memberships live on this server (one type per account, optional expiry), so a game server needs
no membership plugin; an expired membership reads back with `active: false` and counts as none.

Page routes, under `/api/mcmultiverse/accounts/:accountType/:accountUuid` and
`/api/mcrealm/realms/:realmId/accounts/:accountType/:accountUuid`:

| Method | Path | Body | Answer |
|---|---|---|---|
| `GET` | `/inventory`, `/enderchest` | | `{pages}` by page number |
| `GET` / `PUT` | `/inventory/:page`, `/enderchest/:page` | `PUT`: `{contents}`; page 1 to 1000 | `{page}`; `404 page_not_found` |
| `GET` / `PUT` | `/equipment` | `PUT`: `{contents}` | `{equipment}`; `404 equipment_not_found` |
| `PUT` | `/snapshot` | `{inventory: [{page_number, contents}], equipment, enderchest: [...], release_session: {server_id}?}` | `{saved: true}`; every write and the release in one transaction |

A page write creates the account when it is missing. On `/api/mcrealm` an unknown realm is
`404 realm_not_found`.

MCRealm only:

| Method | Path | Body | Answer |
|---|---|---|---|
| `GET` | `/realm-types` | | `{realm_types}` |
| `PUT` | `/realm-types/:code` | `{display_name}` | `{realm_type}`, created or renamed |
| `GET` | `/realms` | | `{realms}` by name, each with its type's `realm_type` code |
| `POST` | `/realms` | `{id?, realm_type, realm_name, display_name, account_type?, account_uuid?}` | `201 {realm}`; `404 realm_type_not_found`; `409 realm_name_taken` or `realm_exists` |
| `GET` / `PATCH` | `/realms/:realmId` | `PATCH`: `{realm_name?, display_name?}` | `{realm}` with `status` (`open` or `closed`). A realm is never deleted |
| `POST` | `/realms/:realmId/open`, `/realms/:realmId/close` | | `{realm}`; `404 realm_not_found`. Closing keeps every page |
| `GET` / `PUT` / `POST` / `DELETE` | `/realms/:realmId/access/rules` | as for worlds | `{rules}` |
| `GET` | `/realms/:realmId/access/:accountType/:accountUuid` | | `{access}`, decided as for worlds against the realm's status and rules |
| `PUT` / `DELETE` | `/realms/:realmId/worlds/:worldId` | | `204`; a world sits in one realm, so `PUT` moves it |
| `GET` | `/worlds/:worldId/realm` | | `{realm}`; `404 world_not_in_realm` |

MCRealm checks a realm's access and then the world's: each check answers for its own subject.

### Many instances (MCRealm only)

One network can run MCRealm on many game server instances, on one machine or many. Each world
is loaded by at most one instance at a time; a player whose world is loaded elsewhere is sent
there with the 1.21 transfer packet and a single use ticket in a cookie, not through a proxy.

| Method | Path | Body | Answer |
|---|---|---|---|
| `GET` | `/instances` | | `{instances}` by name, each with `loaded_worlds` and `alive` (a heartbeat within 30 seconds) |
| `PUT` | `/instances/:serverId` | `{name, host, port, max_worlds}`: the address players are transferred to | `{instance}`; also counts as a heartbeat |
| `POST` | `/instances/:serverId/heartbeat` | | `{heartbeat_at}`; `404 instance_not_found` |
| `DELETE` | `/instances/:serverId` | | `{deregistered}`; releases the instance's leases and tickets |
| `POST` | `/worlds/:worldId/lease` | `{server_id, ttl_seconds?}` (5 to 600, default 30) | `{lease}`, taken or renewed; `409 lease_held` with `holder` (`server_id`, `host`, `port`), `409 instance_full`, `404 instance_not_found` or `world_not_found` |
| `DELETE` | `/worlds/:worldId/lease` | `{server_id}` | `{released}`; only the holder releases |
| `GET` | `/worlds/:worldId/placement` | | `{placement}`: `{state: "loaded", server_id, host, port, expires_at}`, or `{state: "unloaded", suggested}` with the alive instance with room and the fewest worlds, or null |
| `POST` | `/transfers` | `{account_type, account_uuid, world_id, target_server_id}` | `201 {transfer: {ticket, expires_at}}`, valid 30 seconds |
| `POST` | `/transfers/consume` | `{ticket, server_id}` | `{transfer: {account_type, account_uuid, world_id}}` once, on the target instance; `404 ticket_invalid` otherwise |

A lease passes to another instance only when it expired or its holder stopped beating, so an
instance renews its leases with its heartbeat. Tickets are kept by their SHA-256.

World bundles move a world's folder between machines: an instance zips it when it unloads or
closes the world and uploads it; the next instance downloads it before loading.

| Method | Path | Body | Answer |
|---|---|---|---|
| `GET` | `/worlds/:worldId/bundle/info` | | `{bundle}` with `size_bytes`, `sha256`, `uploaded_by`, `updated_at`; `404 bundle_not_found` |
| `GET` | `/worlds/:worldId/bundle` | | the zip, with `x-mcc-content-sha256` |
| `PUT` | `/worlds/:worldId/bundle/:serverId` | the zip as `application/zip`, with `x-mcc-content-sha256` | `{bundle}`; `409 lease_not_held` unless `serverId` holds the lease; `400 checksum_mismatch`; `413 bundle_too_large` past `MCCENTRAL_WORLD_BUNDLE_MAX_MB` |

The upload streams to the storage driver and is never unpacked here. A signed upload signs the
declared `x-mcc-content-sha256` as its body hash, and the bytes must match it.

## The central brain — `/api/mcagents/ask_global`

MCAgents' `ask_global` tool hands a question to an agent that runs **here**, separate from the
one on the game server. Two brains: the game server's agent keeps its own manager, workers and
tools, and only asks this one what needs the whole network or the web.

The brain has two tools of its own:

| Tool | What it does |
|---|---|
| `search_knowledge` | Embeds the query with `CENTRAL_EMBEDDING_MODEL` and ranks the knowledge pages below **and** MCLog's network-wide log by cosine similarity |
| `web_search` | Asks the model again with OpenRouter's web plugin on, and keeps the pages it cites |

It loops for at most `CENTRAL_AGENT_MAX_STEPS` rounds; the last round offers no tools, so a
question always ends in an answer.

**The caller's key pays, and is never stored.** Every call — thinking, embedding, searching —
spends the `token` in the request: the player's own OpenRouter key, or the server's. It is used
for that request and written nowhere.

| Method | Path | Body | Answer |
|---|---|---|---|
| `POST` | `/api/mcagents/ask_global` | `{question, token, model?, api_url?}` | `{answer, sources: [{type, title, ref}], model, steps, total_tokens}` |
| `POST` | `/api/mcagents/knowledge` | `{title, content, source?, token, api_url?}` | `201` and the page; embedded once with the caller's key |
| `GET` | `/api/mcagents/knowledge` | `?limit` | `{knowledge}`, newest first |
| `DELETE` | `/api/mcagents/knowledge/:id` | | `204` |

`model` defaults to `CENTRAL_AGENT_MODEL`. `api_url` points the brain at another
OpenAI-compatible API, for a key that belongs to one: anything but `CENTRAL_OPENROUTER_URL` must
be `https` on a public address, or the request is `400 unsafe_api_url`, because this server would
otherwise call wherever it was told. Redirects are never followed. A failure of the AI API is
`502 ai_api_failed`, with the API's own reason.

Searches only find what was embedded with the same model, so MCLog's `agents.embeddings` model
and `CENTRAL_EMBEDDING_MODEL` must agree for the brain to see the log.
