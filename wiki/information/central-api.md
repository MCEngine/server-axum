# Central Plugin API

[Back to README](../../README.md)

The routes the MCEngine plugins keep their data with, and what all of them share: keys, bodies and ids. A plugin calls them when it has these settings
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

A family is the routes of one plugin or plugin group, and each has a page of its own. The prefix of each is the one its
plugin already calls.

| Prefix | Scope | Plugins |
|---|---|---|
| [`/v1`](central/mcidentity.md) | `identity` | MCIdentity, MCIdentitySkills, MCIdentityRune, MCIdentityCosmetic |
| [`/api/economy`](central/mceconomy.md) | `economy` | MCEconomy, MCEconomyMarket, MCEconomySlayerRewards |
| [`/api/mcagents`](central/mcagents.md) | `mcagents` | MCAgents, with the [central brain](central/central-brain.md) |
| [`/api/mcmembership`](central/mcmembership.md) | `mcmembership` | MCMembership |
| [`/api/mcagents-chat`](central/mcagents-chat.md) | `mcagents-chat` | MCAgentsChat |
| [`/api/mcpackage`](central/mcpackage.md) | `mcpackage` | MCPackage |
| [`/api/mclog`](central/mclog.md) | `mclog` | MCLog |
| [`/api/mcstory`](central/mcstory.md) | `mcstory` | MCStory |
| [`/api/mcmultiverse`](central/mcmultiverse-and-mcrealm.md) | `mcmultiverse` | MCMultiverse |
| [`/api/mcrealm`](central/mcmultiverse-and-mcrealm.md) | `mcrealm` | MCRealm |
| [`/api/mcpass`](central/mcpass.md) | `mcpass` | MCPass |
| [`/api/mcbackpack`](central/mcbackpack.md) | `mcbackpack` | MCBackpack |
| [`/api/mcachievement`](central/mcachievement.md) | `mcachievement` | MCAchievement |
| [`/api/mcparty`](central/mcparty.md) | `mcparty` | MCParty |
| [`/api/mcquest`](central/mcquest.md) | `mcquest` | MCQuest |
| [`/api/mclibs`](central/mclibs.md) | `mclibs` | MCLibs, for the settings and the log of every plugin |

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

- The key asked the [central brain](central/central-brain.md) or searched the log more than `MCCENTRAL_RATE_LIMIT_PER_MINUTE`
  times in a minute. No other request is counted, because a refused save loses what a player did.
- The address sent more than 30 wrong credentials in a minute. A valid key still works from there.
- The request was signed before the server started. Sign it again.

## Bodies

A JSON body has at most 64 MB, in every family, because a page of full shulker boxes is large. More is
`413 payload_too_large` with the limit in `details.limit`. A body has 30 seconds to arrive and one more for each
megabyte of the limit, or the answer is `400 incomplete_body`. The server looks at the key first and reads no body of a
stranger. Only a [world bundle](central/mcmultiverse-and-mcrealm.md#world-bundles) has a limit of its own.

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
