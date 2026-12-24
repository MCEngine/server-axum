---
name: server-expressjs-call-central-api
description: Lets a plugin or client call the central plugin routes of server-expressjs with the master key or a signed request, and handle their errors. Use it when writing or debugging a central storage client for an MCEngine family plugin.
metadata:
  tags: agents/skill plugin/server-expressjs
  updated: "2026-12-24"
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

An MCEngine plugin needs no code for this. Set in its `config.yml`:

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
| `/api/mcmembership` | `mcmembership` | MCMembership | `GET /api/mcmembership/memberships` |
| `/api/mcagents-chat` | `mcagents-chat` | MCAgentsChat | `GET /api/mcagents-chat/sessions/:id` |
| `/api/mcpackage` | `mcpackage` | MCPackage | `GET /api/mcpackage/servers/:serverId/packages` |
| `/api/mclog` | `mclog` | MCLog | `GET /api/mclog/logs` |
| `/api/mcstory` | `mcstory` | MCStory | `GET /api/mcstory/stories` |
| `/api/mcmultiverse` | `mcmultiverse` | MCMultiverse | `GET /api/mcmultiverse/worlds` |
| `/api/mcrealm` | `mcrealm` | MCRealm | `GET /api/mcrealm/realms` |

Bodies are JSON with `Content-Type: application/json`, at most 1 MB (8 MB for `mcmultiverse` and `mcrealm`).

## Master Key

```bash
curl -H "Authorization: Bearer $MCCENTRAL_SERVER_API_KEY" https://api.example.com/v1/professions

curl -H "Authorization: Bearer $MCCENTRAL_SERVER_API_KEY" -H "Content-Type: application/json" \
  -d '{"action":"get_currencies"}' https://api.example.com/api/economy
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
Node 22, in a folder with `npm install @noble/post-quantum@0.7.1`, saved as `central.mjs`:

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
| `404 route_not_found` | Wrong path, or the server has no `MCCENTRAL_SERVER_API_KEY`. |
| `401 invalid_server_token` | Wrong or revoked key, clock more than 60 seconds off, reused nonce, or a proxy changed the path. |
| `403 scope_denied` | The issued key lacks the family's scope. |
| `429 rate_limited` | Wait the seconds in `Retry-After`. |
| `400 validation_failed` | A field is wrong, missing, or unknown on `mcmultiverse` and `mcrealm`. |
| `400 unknown_action` | `/api/economy` routes; `details.known` lists the actions. |
| `404` with another code | Nothing to read, such as `profession_not_worn`. |

## Verification

`GET /v1/professions` (or your family's example) answers 200. A second send of the same signed header
answers 401.
