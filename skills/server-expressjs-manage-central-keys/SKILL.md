---
name: server-expressjs-manage-central-keys
description: Lets an operator issue, list and revoke scoped central API keys of server-expressjs. Use it when a game server should get its own key instead of the master key, or a key leaked.
metadata:
  tags: agents/skill plugin/server-expressjs
  updated: "2026-12-24"
---

# Manage Central API Keys

Outcome: each game server holds its own key, limited to the plugin families it uses.

## When to Use

- Adding a game server, narrowing what one may call, or revoking a key.

## Prerequisites

- A built server (`npm ci && npm run build`) with the same environment as the running one, at least
  `JWT_SECRET`, `DATABASE_PROVIDER` and `DATABASE_URL`. With SQLite, run it from the same folder.
- Central routes are on only when the server has `MCCENTRAL_SERVER_API_KEY`.

## Steps

1. Pick scopes, comma separated: `identity`, `economy`, `mcagents`, `mcmembership`, `mcagents-chat`,
   `mcpackage`, `mclog`, `mcstory`, `mcmultiverse`, `mcrealm`, or `*` for all.

2. Create, list or revoke:

```bash
npm run central-key -- create lobby-1 mcrealm,mcmultiverse
npm run central-key -- list
npm run central-key -- revoke lobby-1
```

In the Docker container:

```bash
docker exec mcengine-server node dist/cli/central-key.js create lobby-1 mcrealm,mcmultiverse
```

3. `create` prints `mcc_<id>.<seed>` once. Put it in the plugin's `central_server.token` on that game
   server only. The server stores just the public key and cannot show it again.

4. The plugin must be able to sign requests with ML-DSA-65. An issued key does not work as a bearer token.

## Verification

`npm run central-key -- list` shows the key and its scopes. After `revoke`, a request signed with it
answers `401 invalid_server_token`.
