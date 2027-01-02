# MCMultiverse and MCRealm

[Back to Central Plugin API](../central-api.md)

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

## Items on their way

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

## Instances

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

## World Bundles

Only under `/api/mcrealm`. A bundle is the zipped folder of a world. An instance uploads it when it unloads the world,
and the next one downloads it before it loads the world.

| Method | Path | Body | Answer |
|---|---|---|---|
| `GET` | `/worlds/{world_id}/bundle/info` | | `{bundle}` with `size_bytes`, `sha256`, `uploaded_by`, `updated_at`; `404 bundle_not_found` |
| `GET` | `/worlds/{world_id}/bundle` | | the zip, with `x-mcc-content-sha256` |
| `PUT` | `/worlds/{world_id}/bundle/{server_id}` | the zip as `application/zip`, with `x-mcc-content-sha256` | `{bundle}`; `409 lease_not_held` unless `serverId` holds the lease; `400 checksum_mismatch`; `413 bundle_too_large` past `MCCENTRAL_WORLD_BUNDLE_MAX_MB` |

`x-mcc-content-sha256` is the SHA-256 of the zip in lower case hex, or the answer is `400 content_sha256_required`. A
signed upload uses it as its body hash. The server never unpacks a bundle.

## Events, Visits and Metrics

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
