---
name: server-axum-manage-central-keys
description: Lets an operator issue, list and revoke scoped central API keys of server-axum. Use it when a game server should get its own key instead of the master key, or a key leaked.
metadata:
  tags: agents/skill plugin/server-axum
  updated: "2026-12-25"
---

# Manage Central API Keys

Outcome: each game server holds its own key, limited to the plugin families it uses.

## When to Use

- Adding a game server, narrowing what one may call, or revoking a key.

## Prerequisites

- The `server-axum` binary with the same environment as the running server, at least `JWT_SECRET`,
  `DATABASE_PROVIDER` and `DATABASE_URL`. With a relative SQLite path, run it from the same folder.
  In a Docker container of the server the environment is already there.
- The plugin signs requests with ML-DSA-65, which it does with a current MCLibs. An issued key does not work as a
  bearer token.

The server needs no `MCCENTRAL_SERVER_API_KEY` for issued keys. When every game server has one, unset the master key.

## Steps

1. Pick scopes, comma separated without spaces: `identity`, `economy`, `mcagents`, `mcmembership`,
   `mcagents-chat`, `mcpackage`, `mclog`, `mcstory`, `mcmultiverse`, `mcrealm`, `mcpass`, `mcbackpack`,
   `mcachievement`, `mcparty`, `mcquest`, `mclibs`, or `'*'` for all.

2. Create the key. A name has up to 64 letters, digits, dots, hyphens or underscores and is used once.

```bash
server-axum central-key create lobby-1 mcrealm,mcpass
```

For a container named `server-axum`:

```bash
docker exec server-axum server-axum central-key create lobby-1 mcrealm,mcpass
```

3. The last line is the key, `mcc_<id>.<seed>`. Put it in `central_server.token` of the plugin on that game
   server only. It is not shown again: the server stores only the public key.

4. List or revoke keys. The running server follows at once, without a restart.

```bash
server-axum central-key list
server-axum central-key revoke lobby-1
```

A revoked name stays taken. Give the next key another name.

## Errors

| Message | Fix |
|---|---|
| `A key named lobby-1 already exists.` | Use another name. |
| `Invalid environment configuration:` | Set the variables listed under it. |
| `Unknown scope: ...` | Correct the scope. The message lists all of them. |
| `Usage: ...` | Correct the command. |

## Verification

`server-axum central-key list` prints a line with the name, id, scopes, state and last use. After `revoke`
its state is `revoked` with the time, and a request signed with the key answers `401 invalid_server_token`.
