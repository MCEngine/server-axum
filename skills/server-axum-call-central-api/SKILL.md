---
name: server-axum-call-central-api
description: Lets a plugin or client call the central plugin routes of server-axum with the master key or a signed request, and handle their errors. Use it when writing or debugging a central storage client for an MCEngine family plugin.
metadata:
  tags: agents/skill plugin/server-axum
  updated: "2026-12-25"
---

# Call the Central Plugin API

Outcome: an authenticated request to a central route, with errors handled.

## When to Use

- A game server or tool reads or writes plugin data on the central server.

Not for the `/api/v1` routes (accounts, products, downloads). They take account tokens.

## Prerequisites

- The server address, such as `https://api.example.com`, without a trailing slash.
- One credential: the server's `MCCENTRAL_SERVER_API_KEY` (master key, every family), or an issued key
  `mcc_<id>.<seed>` with the scope of the family. Never commit either.
- `GET /health` needs no credential. Call it to check the address.

An MCEngine plugin needs no code for this. An operator sets these settings of the plugin with
`/mclibs settings set {Plugin} {setting} {value}`, and the token with
`/mclibs settings secret {Plugin} central_server.token`. MCLibs itself has them in its `config.yml`:

```yaml
database:
  type: "central"
central_server:
  url: "https://api.example.com"
  token: ""   # the key
  timeout_seconds: 120
```

## Families

| Prefix | Scope | Used by | Example |
|---|---|---|---|
| `/v1` | `identity` | MCIdentity and its add-ons | `GET /v1/professions` |
| `/api/economy` | `economy` | MCEconomy, Market, SlayerRewards | `POST /api/economy` |
| `/api/mcagents` | `mcagents` | MCAgents | `GET /api/mcagents/platforms` |
| `/api/mcmembership` | `mcmembership` | MCMembership | `GET /api/mcmembership/memberships?account_type=player&account_uuid={uuid}` |
| `/api/mcagents-chat` | `mcagents-chat` | MCAgentsChat | `GET /api/mcagents-chat/sessions/{uuid}` |
| `/api/mcpackage` | `mcpackage` | MCPackage | `GET /api/mcpackage/servers/{uuid}/packages` |
| `/api/mclog` | `mclog` | MCLog | `GET /api/mclog/logs` |
| `/api/mcstory` | `mcstory` | MCStory | `GET /api/mcstory/stories` |
| `/api/mcmultiverse` | `mcmultiverse` | MCMultiverse | `GET /api/mcmultiverse/worlds` |
| `/api/mcrealm` | `mcrealm` | MCRealm | `GET /api/mcrealm/realms` |
| `/api/mcpass` | `mcpass` | MCPass | `GET /api/mcpass/definitions` |
| `/api/mcbackpack` | `mcbackpack` | MCBackpack | `GET /api/mcbackpack/backpacks/{uuid}` |
| `/api/mcachievement` | `mcachievement` | MCAchievement | `GET /api/mcachievement/accounts/{type}/{uuid}/progress` |
| `/api/mcparty` | `mcparty` | MCParty | `GET /api/mcparty/parties?name={name}` |
| `/api/mcquest` | `mcquest` | MCQuest | `GET /api/mcquest/quests` |
| `/api/mclibs` | `mclibs` | MCLibs, for the settings and the log of every plugin | `GET /api/mclibs/settings/{plugin}`, `POST /api/mclibs/log/entries` |

Bodies are JSON with `Content-Type: application/json`, at most 64 MB. Do not compress a body.

In a path, `{type}` is the type of an account, such as `player`: a lower case letter, then up to 49 lower case
letters, digits or underscores. `{uuid}` is a UUID with hyphens. The field names and answers of each route are in
`wiki/information/central/` of `https://github.com/MCEngine/server-axum`, one page per plugin.

## Master Key

```bash
curl -H "Authorization: Bearer $MCCENTRAL_SERVER_API_KEY" https://api.example.com/v1/professions

curl -H "Authorization: Bearer $MCCENTRAL_SERVER_API_KEY" -H "Content-Type: application/json" \
  -d '{"action":"get_currencies"}' https://api.example.com/api/economy
```

A write to one of the newer families, which answers 204 without a body:

```bash
curl -i -X PUT -H "Authorization: Bearer $MCCENTRAL_SERVER_API_KEY" -H "Content-Type: application/json" \
  -d '{"progress":[{"achievementId":"first_blood","tier":1,"unlockedAt":1766566800000}]}' \
  https://api.example.com/api/mcachievement/accounts/player/069a79f4-44e9-4726-a5be-fca90e38aaf5/progress
```

An issued key is not a bearer token. It must sign.

## Signed Request with an Issued Key

The header is `Authorization: MCC-MLDSA65 key=<id>,ts=<unix ms>,nonce=<base64url>,sig=<base64url>`.
The signature is ML-DSA-65 (FIPS 204, pure mode, empty context) over these six lines joined by `\n`:

```
MCC-MLDSA65-v1
<METHOD in upper case>
<path and query exactly as sent>
<ts>
<nonce, 16 to 64 base64url characters, new for every request>
<SHA-256 of the body bytes in lower-case hex; of zero bytes without a body>
```

`id` is the part between `mcc_` and the dot. The key pair is derived from the 32 byte seed after the dot.
Any language with ML-DSA-65 works. This example is for Node 22 or newer, in a folder with `npm install @noble/post-quantum@0.7.1`, saved as `central.mjs`:

```js
import { createHash, randomBytes } from 'node:crypto';
import { ml_dsa65 } from '@noble/post-quantum/ml-dsa.js';

const [id, seed] = process.env.CENTRAL_KEY.slice('mcc_'.length).split('.');
const { secretKey } = ml_dsa65.keygen(new Uint8Array(Buffer.from(seed, 'base64url')));

export async function central(base, method, path, json) {
  const body = json === undefined ? '' : JSON.stringify(json);
  const ts = Date.now();
  const nonce = randomBytes(18).toString('base64url');
  const hash = createHash('sha256').update(body).digest('hex');
  const message = ['MCC-MLDSA65-v1', method, path, ts, nonce, hash].join('\n');
  const sig = Buffer.from(ml_dsa65.sign(new TextEncoder().encode(message), secretKey)).toString('base64url');
  const response = await fetch(base + path, {
    method,
    headers: {
      authorization: `MCC-MLDSA65 key=${id},ts=${ts},nonce=${nonce},sig=${sig}`,
      ...(body && { 'content-type': 'application/json' }),
    },
    body: body || undefined,
  });
  const text = await response.text();
  return { status: response.status, data: text ? JSON.parse(text) : null };
}
```

```js
import { central } from './central.mjs';

console.log(await central('http://localhost:3000', 'POST', '/api/economy', { action: 'get_currencies' }));
```

For the MCRealm world bundle upload only, send `x-mcc-content-sha256` with the hex hash of the zip and sign
that hash as the body hash.

## Errors

The body is `{"error": {"code": "...", "message": "...", "details": {}}}`. Branch on `code`.

| Status and code | Cause and fix |
|---|---|
| `404 route_not_found` | Wrong path or method. |
| `401 invalid_server_token` | Wrong or revoked key, clock more than 60 seconds off, reused nonce, or a proxy changed the path. |
| `403 scope_denied` | The issued key lacks the family's scope. |
| `429 rate_limited` | Wait the seconds in `Retry-After`, then sign again and send. It comes from too many brain questions or log searches of one key, 30 wrong credentials in a minute, or a signature made before the server started. |
| `400 validation_failed` | A field is wrong or missing. `mcmultiverse` and `mcrealm` also refuse an unknown field. |
| `400 unknown_action` | `/api/economy` routes; `details.known` lists the actions. |
| `413 payload_too_large` | The body is over the limit in `details.limit`. |
| `404` with another code | Nothing to read, such as `profession_not_worn`. |
| `409` with another code | Another server or an older value is in the way, such as `session_lost`, `lock_lost` or `world_name_taken`. Read again before you write. Never send the same body again. |

## Verification

`GET /v1/professions`, or a read of your family, answers 200. A second send of the same signed header answers
401.
