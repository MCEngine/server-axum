# Data Model

[Back to README](../../README.md)

Every table, what its columns mean, and the rules the database keeps by itself. The exact definition is in
`src/db/migrations/`.

## Conventions

- **Ids are ULIDs** of 26 characters, made by the server. They sort by time and cannot be guessed. Tables of the
  plugins use the ids the plugins know: UUIDs, codes, or numbers the database counts.
- **Times are UTC** and named `*_at`. Nearly every table has `created_at`, and those whose rows change have
  `updated_at`. The tables below leave both out.
- **A closed set of values is a text with a `check`**, not a type of the database.
- **A cooldown is stored as the time of the last change**, so a change of the 30 days works for old rows too.

| Written here | SQLite | PostgreSQL | MySQL, MariaDB |
|---|---|---|---|
| id | `text` | `char(26)` | `char(26)` |
| time | `text`, ISO 8601 | `timestamptz` | `datetime(3)` |
| text | `text` | `text` | `text`, 64 KB |
| long text | `text` | `text` | `mediumtext`, 16 MB |
| JSON | `text` | `jsonb` | `json` |

## Accounts

Users and organizations are one kind of thing with one set of handles, so a user cannot take the handle of an
organization.

### `accounts`

| Column | Type | Notes |
|---|---|---|
| `id` | id, key | |
| `type` | `user`, `org` | Never changes |
| `status` | text | `active` by default |

### `account_profiles`

| Column | Type | Notes |
|---|---|---|
| `account_id` | id, key | Goes with the account |
| `handle` | `varchar(39)`, unique | Lower case, kept so by a `check` |
| `display_name` | `varchar(64)` | |
| `handle_changed_at` | time, null | Null until the first change. The next one is possible 30 days later |
| `avatar_url`, `bio` | text, null | |

### `account_handle_history`

`account_id`, `handle` and `released_at` of every handle an account gave up. It is a record only: somebody else can take
a released handle at once.

### `account_emails`

| Column | Type | Notes |
|---|---|---|
| `id` | id, key | |
| `account_id` | id | Goes with the account |
| `email` | `varchar(254)`, unique | One address belongs to one account |
| `is_primary` | boolean | At most one for each account. Only a verified address can become it |
| `verified_at` | time, null | |

### `org_members`

| Column | Type | Notes |
|---|---|---|
| `org_id`, `user_id` | id, key together | Go with either account |
| `role` | `owner`, `admin`, `maintainer`, `member` | Exactly one `owner` for each organization |
| `invited_by` | id, null | |

| Role | May |
|---|---|
| `owner` | Everything, and hand the organization over |
| `admin` | Manage members, settings, tokens and slugs, delete products, and what a maintainer may |
| `maintainer` | Create and change products, publish and delete versions |
| `member` | See private products |

### `org_settings`

| Column | Type | Notes |
|---|---|---|
| `org_id` | id, key | |
| `membership_tier` | text | `free` by default |
| `storage_quota_bytes` | `bigint` | For the whole organization |
| `storage_used_bytes` | `bigint` | Changed in the transaction that adds or deletes a file, by an update that fails over the quota |
| `max_file_bytes` | `bigint` | For one jar |

| Tier | Storage | Largest file |
|---|---|---|
| `free` | 1 GiB | 32 MiB |
| `pro` | 50 GiB | 256 MiB |
| `enterprise` | 512 GiB | 1 GiB |

No route changes the tier.

## Sign-In

### `credentials`

`account_id` (key), `password_hash` and `password_updated_at`. The hash is scrypt with its parameters and salt in the
text. Only a user has a row.

### `sessions`

One row for each signed-in device.

| Column | Type | Notes |
|---|---|---|
| `id` | id, key | |
| `account_id` | id | Goes with the account |
| `refresh_token_hash` | `char(64)`, unique | SHA-256. Access tokens are not stored |
| `previous_refresh_token_hash` | `char(64)`, index | The hash that the last refresh replaced. A token that comes back is known by it |
| `device_label` | `varchar(64)`, null | |
| `user_agent` | text, null | |
| `ip_last_seen` | `varchar(45)`, null | |
| `last_used_at`, `expires_at` | time | |
| `revoked_at` | time, null | |

### `api_tokens`

| Column | Type | Notes |
|---|---|---|
| `id` | id, key | |
| `owner_account_id` | id | The user or organization the token acts for |
| `name` | `varchar(64)` | |
| `token_prefix` | `char(8)`, indexed | Not secret. Finds the row, and tells tokens apart in a list |
| `token_hash` | `char(64)`, unique | SHA-256. A token is random, so it needs no slow hash |
| `scopes` | text | A JSON list |
| `expires_at`, `last_used_at`, `revoked_at` | time, null | |
| `created_by` | id | The person who made it |

### `identities` and `verification_tokens`

`identities` links an account of another provider (`provider`, `provider_user_id`) to a user. `verification_tokens` holds
the digests for verifying an address and for resetting a password, told apart by `purpose`. No route writes to them yet.

## Catalogue

### `products`

| Column | Type | Notes |
|---|---|---|
| `id` | id, key | |
| `slug` | `varchar(64)`, unique | Lower case. Unique on the whole server, so an address needs no organization |
| `owner_org_id` | id | An account of type `org`. The server checks this, the database cannot |
| `name`, `summary` | `varchar(128)`, `varchar(256)` | |
| `description` | text, null | Markdown |
| `kind` | `bukkit_plugin`, `mod_client`, `mod_server` | |
| `repo_url`, `homepage_url` | text, null | |
| `license` | `varchar(64)`, null | |
| `visibility` | `public`, `unlisted`, `private` | `public` by default |
| `slug_changed_at` | time, null | As `handle_changed_at` |
| `downloads_count` | `bigint` | |
| `deleted_at` | time, null | A deleted product keeps its row, because events point to it |

`product_slug_history` does for slugs what `account_handle_history` does for handles.

### `product_versions`

| Column | Type | Notes |
|---|---|---|
| `id` | id, key | |
| `product_id` | id | |
| `version` | `varchar(64)` | Unique in the product |
| `version_norm` | `varchar(64)`, indexed | Sorts versions as text |
| `channel` | `release`, `beta`, `alpha` | |
| `changelog` | text, null | |
| `is_latest` | boolean | At most one for each channel of a product |
| `published_at` | time, null | |

`version_norm` has four numbers of five digits, and `|` with the suffix. `1.10.0-beta.1` becomes
`00001.00010.00000.00000|beta.1`. As plain text `1.9.0` would come after `1.10.0`.

### `product_files`

| Column | Type | Notes |
|---|---|---|
| `version_id` | id, **key** | So a version has at most one jar |
| `file_name` | `varchar(255)` | The name for the download. No slash and no backslash, kept so by a `check` |
| `storage_key` | `varchar(255)`, unique | Made by the server. The only thing that leads to a file |
| `size_bytes` | `bigint` | Over 0 |
| `sha256` | `char(64)` | |
| `content_type` | `varchar(64)` | |
| `uploaded_by` | id, null | |
| `upload_source` | `web`, `ci` | |

### `product_compatibility`

`version_id`, `platform` and `minecraft_version`, all three the key.

## Fleet

### `minecraft_servers`

| Column | Type | Notes |
|---|---|---|
| `id` | id, key | |
| `owner_account_id` | id | |
| `server_key` | `char(26)`, unique | What the plugin on the server knows itself by |
| `name` | `varchar(64)` | |
| `server_url` | text, null | One owner uses an address once, which the server checks and not the database. Two owners may use the same |
| `platform`, `mc_version`, `agent_version` | text, null | As the server reported them |
| `last_seen_at` | time, null | |

### `server_plugins`

| Column | Type | Notes |
|---|---|---|
| `server_id`, `plugin_id` | key together | `plugin_id` is the `name` in the `plugin.yml` |
| `product_id` | id, null | |
| `installed_version`, `installed_sha256` | null | What the server reported |
| `desired_version` | `varchar(64)`, null | What the panel asked for. The difference is the work of the server |
| `state` | `installed`, `pending_update`, `pending_delete`, `failed` | |
| `last_error` | text, null | |

### `external_sources`

`source_type`, `source_ref`, and the `product_id` and `server_id` it was fetched for, each of them may be null. `account_id`
is who asked for it. `storage_key`, `file_name`, `size_bytes` and `sha256` name the file. Both are deleted after a day.

## Logs

`audit_events` is what people do. `actor_account_id` and `actor_token_id` say who, `subject_type` and `subject_id` to
what, `action` and `metadata` (JSON) what, and `ip` and `user_agent` from where.

`fleet_events` is what servers do: `server_id`, `product_id`, `version_id`, `action`, `detail` (JSON) and `bytes_sent`.

Neither is ever cleaned up by the server.

## News

`news` holds `author_account_id`, `title`, `summary`, `body` (Markdown) and `hidden_at`, which is null for a visible
article.

## Central Plugin Data

The tables behind the [Central Plugin API](central-api.md). The name starts with the plugin. No table here points to
`accounts` above: a player is not a person who signs in.

### `central_api_keys`

The issued keys: `id` (a UUID, the `key` of a signature), `name` (unique), `public_key` (Base64 of the 1952 bytes of an
ML-DSA-65 public key), `scopes` (separated by commas, or `*`), `last_used_at` (written at most once a minute) and
`revoked_at`.

### MCIdentity

| Table | Key | Notes |
|---|---|---|
| `mcidentity_professions` | `system_code` | |
| `mcidentity_keys` | `key_uuid` | `stat_points`, the nine stats, and `worn_by`, unique, the player wearing the key |
| `mcidentity_options` | `name` | `is_enabled`, such as `drop_on_death` |
| `mcidentity_player_stats` | `player_uuid` | Written before 1.14.0, no longer read |
| `mcidentity_player_professions` | `player_uuid` | `profession_code`, the one profession the player wears |
| `mcidentity_player_profession_progress` | (`player_uuid`, `profession_code`) | `level` and `exp`, kept while another profession is worn |
| `mcidentity_profession_wears` | counted `id` | `player_uuid`, `profession_code`, `worn_at`, `removed_at`, causes, `played_seconds` |
| `mcidentity_skills`, `mcidentity_runes` | `system_code` | What the add-ons offer |
| `mcidentity_equipped_skills`, `mcidentity_equipped_runes` | (`player_uuid`, `slot`) | `item_code` holds a whole serialized item for a skill (long text), or the code of a rune. `skill_code` of a skill is unique for each player. No reference to the player, because an add-on may write first |
| `mcidentity_cosmetics` | `player_uuid` | `skin` and `aura` |

### MCEconomy, Market and SlayerRewards

| Table | Key | Notes |
|---|---|---|
| `mceconomy_accounts` | (`account_type`, `account_uuid`) | |
| `mceconomy_currencies` | counted `id` | `system_code` unique; `is_transferable` |
| `mceconomy_wallets` | (`account_type`, `account_uuid`, `currency_id`) | Goes with the account. `amount` is `bigint` |
| `mceconomy_logs` | counted `id` | Every transaction |
| `mceconomy_operations` | `operation_id` | The changes of balances of the last 24 hours, so a repeated one does nothing |
| `market_items` | (`market_name`, `item_index`) | Prices are `bigint`. The plugin writes `-1` for "not for sale" |
| `slayerrewards_kills`, `slayerrewards_rewards` | counted `id` | Kept for 90 days for each player |

### MCAgents

| Table | Key | Notes |
|---|---|---|
| `mcagents_platforms` | counted `id` | `display_name` unique |
| `mcagents_models` | (`platform_id`, `model_id`) | Goes with the platform |
| `mcagents_accounts` | (`account_type`, `account_uuid`, `platform_id`) | Goes with the platform. `token` was encrypted by the plugin |
| `mcagents_modalities` | (`account_type`, `account_uuid`, `modality`) | The model for a kind of AI work and whether it is on, `null` where nothing was chosen |
| `mcagents_modes` | (`account_type`, `account_uuid`) | How often the account is asked before a tool runs |
| `mcagents_limits` | (`account_type`, `account_uuid`, `limit_name`) | How many slave agents and rounds it allows |
| `mcagents_prompts` | (`account_type`, `account_uuid`, `prompt_id`) | Saved prompts and the tools they may use |

### MCMembership, MCAgentsChat, MCPackage, MCLog and MCLibs

| Table | Key | Notes |
|---|---|---|
| `mcmembership_titles` | `id` | `name` is unique and may change |
| `mcmembership_memberships` | (`account_type`, `account_uuid`, `title_id`) | Null in `ended_at` never ends |
| `mcmembership_history` | counted `id` | One row for each time an account got a title, with who gave it, when it should end, when it ended and why. Never deleted |
| `mcagentschat_sessions` | `session_id` | `turns` is a JSON list |
| `mcpackage_packages` | (`server_id`, `platform`, `project_id`) | `installed_time` is text, as the plugin wrote it |
| `plugin_settings` | (`plugin`, `setting`) | `value` is JSON text. MCLibs encrypts the secret ones, with a key this server never gets |
| `plugin_log` | `id`, a UUID from the game server | The event log and the audit log of every plugin but MCMultiverse and MCRealm. `is_audit` tells them apart. `attributes` is JSON text. Kept until MCLibs asks to delete the entries before a moment |
| `plugin_log_server` | `server_id` | The key that writes for this server |
| `plugin_statistic` | `bucket`, `plugin`, `player_id`, `subject`, `event_type` | How many `times` something happened in a day, a month or a year, with what came in and what went out. An empty `player_id` is all players, an empty `subject` all subjects. Never deleted |
| `mclog_logs` | counted `id` | Kept until the plugin asks to delete the entries before a moment |
| `mclog_embeddings` | (`log_id`, `model_name`) | Goes with the entry. `embedding` is a JSON list. The server compares vectors itself, so no database needs a type for them |

### MCStory

| Table | Key | Notes |
|---|---|---|
| `mcstory_stories` | `id`, a UUID | A story about the world has no account |
| `mcstory_achievements` | (`account_type`, `account_uuid`, `achievement_key`) | |
| `mcstory_achievement_types` | `achievement_key` | The title and description of a key, set by its first award |

### Shared by the Universe Plugins

MCMultiverse, MCRealm, MCPass, MCBackpack and MCAchievement share the accounts in `universe_accounts`. The other tables
here belong to MCMultiverse and MCRealm.

| Table | Key | Notes |
|---|---|---|
| `universe_accounts` | (`account_type`, `account_uuid`) | |
| `universe_account_property` | the account | `inventory_page_limit`, `enderchest_page_limit` and `personal_world_limit`, 1 by default |
| `universe_account_session` | the account | The game server that holds the account, and since when |
| `universe_account_membership` | the account | One `membership_type`, with an optional `expires_at` |
| `universe_account_names` | the account | `name`, unique inside its `account_type`. It finds an account and is no key of anything |
| `universe_worlds` | `id`, a UUID | An optional owner, who cannot be deleted while the world is there |
| `universe_world_property` | `world_id` | `world_name`, the folder (unique), `environment`, `status` `open` or `closed`, and `is_drop_on_death` |
| `universe_world_access` | `id` | `rule` (`require`, `allow`, `deny`) with a `membership_type` or an account |
| `universe_world_chest` | `id` | One block, unique by `world_id`, `x`, `y`, `z`. A double chest is two rows |

### MCMultiverse and MCRealm

`{family}` is `mcmultiverse` or `mcrealm`. Only the tables of MCRealm have a realm and a universe.

| Table | Key | Notes |
|---|---|---|
| `mcmultiverse_account_inventory`, `mcmultiverse_account_enderchest` | the account, `page_number` | `contents` is long text |
| `mcmultiverse_account_equipment` | the account | The same |
| `mcrealm_account_inventory`, `mcrealm_account_enderchest` | `realm_id`, the account, `page_number` | The same |
| `mcrealm_account_equipment` | `realm_id`, the account | The same |
| `mcrealm_realm_types` | counted `id` | `system_code` is unique |
| `mcrealm_realms` | `id`, a UUID | A type and an optional owner |
| `mcrealm_realm_property` | `realm_id` | `realm_name` (unique), `display_name`, `status` |
| `mcrealm_realm_access` | `id` | As `universe_world_access` |
| `mcrealm_universes` | `id`, a UUID | `universe_name`, unique in its realm. A new realm gets `main` |
| `mcrealm_universe_worlds` | `world_id` | So a world is in one universe. `world_name`, unique in its universe |
| `mcrealm_instances` | `server_id` | Address, `max_worlds`, `heartbeat_at` |
| `mcrealm_world_leases` | `world_id` | So one instance loads a world. `server_id`, `expires_at` |
| `{family}_activity_event`, `{family}_activity_audit` | `id`, a UUID | What happened, and what an administrator changed. `attributes` is a JSON object of texts |
| `{family}_activity_stay` | `id`, a UUID | One player in one world, from `entered_at` to `seen_at`. `is_open` while it goes on, `is_estimated` when the server was lost |
| `{family}_activity_first` | `scope_kind`, `scope_id`, `player_id` | When a player was there for the first time. Never deleted, so a new player is counted once |
| `{family}_activity_sample` | `id`, a UUID | `metrics` is a JSON object of numbers |
| `{family}_activity_period` | `kind`, `zone`, `scope_kind`, `scope_id`, `from_at` | A calculated report. It can be calculated again from the stays while they are kept |
| `{family}_activity_state` | `name` | Which server calculates, and until when everything is calculated |
| `{family}_activity_server` | `server_id` | The key that writes for this server |
| `{family}_activity_server_type` | `server_id`, `since_at` | The server software this server runs since then, as free text. Never deleted, one row for each change |
| `mcrealm_transfer_tickets` | `ticket_hash`, a SHA-256 | Who may arrive where until when. Deleted when used or too old |
| `mcrealm_world_bundles` | `world_id` | `storage_key`, `size_bytes`, `sha256`, `uploaded_by`. A replaced file is deleted |

### MCPass, MCBackpack and MCAchievement

| Table | Key | Notes |
|---|---|---|
| `mcpass_definitions` | `id`, a text | `head_texture`, the display `name` (blank means the id), and the price of a level: `currency`, `level_cost`, `max_level` |
| `mcpass_items` | (`pass_id`, `page_index`) | Goes with the definition. `contents` is long text |
| `mcpass_passes` | counted `id` | Unique by account and `mcpass_id`. `is_active`, `points`, `level`, `ends_at`. Goes with the account |
| `mcbackpack_backpacks` | `id`, a UUID | `texture`, `password_hash` (scrypt), `size`, `contents` (long text), `lock_server_id` and `locked_at` for the server that has it open, and an optional owner, who cannot be deleted while the backpack is there |
| `mcachievement_definitions` | `id`, a text | `definition`, JSON only the plugin reads |
| `mcachievement_progress` | the account, `achievement_id`, `scope` | `amount`, and `unlocked_at` or null. Goes with the account |

### MCParty

| Table | Key | Notes |
|---|---|---|
| `mcparty_parties` | `party_id`, a UUID | `name`, unique. `leader`, the UUID of a member |
| `mcparty_members` | `player`, a UUID | So a player is in one party. `player_name`, `party_id`. Goes with the party |
| `mcparty_returns` | `party_id` | A disbanded party whose items its last leader, `heir`, did not get yet |

### MCQuest

| Table | Key | Notes |
|---|---|---|
| `mcquest_quests` | `quest_id` | `definition`, JSON only the plugin reads |
| `mcquest_progress` | `player`, `quest_id`, `scope` | `period`, `status`, `progress`, `attempts`, `successes`, `deadline`, `started_at` |
| `mcquest_clears` | `player`, `quest_id`, `scope`, `ended_at`, `id` | `period`, `started_at`; one row per clear, never deleted |
| `mcquest_places` | `quest_id`, `scope` | `taken`, how many places of a limited quest are gone |
| `mcquest_winners` | `quest_id`, `scope`, `player` | Who has a place |

### Central Brain

| Table | Key | Notes |
|---|---|---|
| `mcagents_knowledge` | counted `id` | `title`, `content`, `source` |
| `mcagents_knowledge_embeddings` | (`knowledge_id`, `model_name`) | As `mclog_embeddings` |

## Rules the Database Keeps

| Rule | Kept by |
|---|---|
| A handle, a slug and an email address are used once | Unique columns |
| An account has at most one primary address | Unique index over the primary ones |
| An organization has at most one owner | Unique index over the owners |
| A version number is used once in a product | Unique `(product_id, version)` |
| A channel has at most one latest version | Unique index over the latest ones |
| A version has at most one jar | `product_files.version_id` is the key |
| A plugin is once on a server | Key `(server_id, plugin_id)` |

MySQL and MariaDB have no index over a part of the rows. There a generated column holds a value for the rows that count
and null for the others.

**MySQL 8 ignores a reference that is written beside a column.** On MySQL such rows are not deleted with the row they
belong to. SQLite, PostgreSQL and MariaDB do it. References over two columns, such as those to `universe_accounts`, work
on all four.

## Migrations

`src/db/migrations/` has one file for each step, and the server applies the missing ones at start, in order.

| Step | What it adds |
|---|---|
| `001`, `002` | Everything of `/api/v1`, and the news |
| `003` to `009` | MCIdentity, MCEconomy, MCAgents, MCMembership, MCAgentsChat, MCPackage, MCLog, the brain and MCStory |
| `010` to `016` | MCMultiverse and MCRealm, and the issued keys |
| `017` | Long text for equipped skills |
| `018` | MCPass |
| `019` | MCBackpack |
| `020` | MCAchievement |
| `021` | 50 characters for `account_type` of MCEconomy and MCAgents |
| `022` | Long text on MySQL and MariaDB for news, product descriptions, changelogs, stories, market items, conversations, chat sessions, the log, the knowledge pages and their vectors |
| `023` to `027` | Unique keys and columns that keep two servers from writing one thing twice, for MCEconomy, MCBackpack, mirrors and skills, and an index for MCLog |
| `028` | Whether items drop on death in a world |
| `029` | Universes in a realm. Each realm gets `main`, with the worlds it had |
| `030` | The replaced refresh token of a session |
| `031` | Names of accounts of MCMultiverse and MCRealm |
| `032` | The plugin of an open chat session, in place of its mode |
| `033` | Settings of every plugin |
| `034` | Agent mode of each player |
| `035` | MCParty |
| `042` | Titles of MCMembership, which a membership names by id. The membership rows of before are dropped |
| `043` | Definitions of MCAchievement, and progress per scope. Progress stored before is dropped |
| `044` | Display name of an MCPass pass |
| `045` | Achievement titles of MCStory, one row per key |
| `054` | A model and a switch for each kind of AI work of MCAgents. The selected models and the conversations of before are dropped |

The applied steps are in `kysely_migration`, and `kysely_migration_lock` keeps two servers from migrating at once. The
names come from the TypeScript server, whose databases go on without a change.
