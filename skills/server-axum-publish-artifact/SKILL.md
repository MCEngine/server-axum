---
name: server-axum-publish-artifact
description: Lets a developer or CI job publish a plugin or mod jar to server-axum, from creating the organization to uploading a version. Use it when releasing a jar to the central artifact catalogue.
metadata:
  tags: agents/skill plugin/server-axum
  updated: "2026-12-24"
---

# Publish an Artifact

Outcome: a version of a product is stored and can be downloaded.

## When to Use

- A jar should be released to the catalogue, by hand or from CI.

## Prerequisites

- The server address. The examples use `BASE=http://localhost:3000`. Use HTTPS for a real server.
- `curl` and `jq`.
- The jar has the descriptor of its kind: `plugin.yml` or `paper-plugin.yml` for `bukkit_plugin`, and
  `fabric.mod.json`, `META-INF/mods.toml` or `META-INF/neoforge.mods.toml` for `mod_client` and `mod_server`.

## Steps

Steps 1 to 4 are done once for a new publisher.

1. Register with a password of 12 characters or more. This also signs you in for 15 minutes.

```bash
SESSION=$(curl -sS --fail-with-body -X POST "$BASE/api/v1/auth/register" -H "Content-Type: application/json" \
  -d "{\"handle\":\"alice\",\"displayName\":\"Alice\",\"email\":\"alice@example.com\",\"password\":\"$PASSWORD\"}" \
  | jq -r .access_token)
```

With an existing account, or after the 15 minutes, sign in instead:

```bash
SESSION=$(curl -sS --fail-with-body -X POST "$BASE/api/v1/auth/login" -H "Content-Type: application/json" \
  -d "{\"email\":\"alice@example.com\",\"password\":\"$PASSWORD\"}" | jq -r .access_token)
```

2. Create an organization. Only an organization owns products.

```bash
curl -sS --fail-with-body -X POST "$BASE/api/v1/orgs" -H "Authorization: Bearer $SESSION" \
  -H "Content-Type: application/json" -d '{"handle":"example-org","displayName":"Example Org"}'
```

3. Create the product. `slug` has 2 to 64 lower case letters, digits and hyphens, and is unique on the
   server. `kind` is `bukkit_plugin`, `mod_client` or `mod_server`. `visibility` is `public`, `unlisted`
   or `private`.

```bash
curl -sS --fail-with-body -X POST "$BASE/api/v1/products" -H "Authorization: Bearer $SESSION" \
  -H "Content-Type: application/json" \
  -d '{"slug":"example-plugin","orgHandle":"example-org","name":"Example Plugin","summary":"Does one thing.","kind":"bukkit_plugin","visibility":"public"}'
```

4. Create an organization token. It is shown once. Store it as a CI secret.

```bash
TOKEN=$(curl -sS --fail-with-body -X POST "$BASE/api/v1/orgs/example-org/tokens" \
  -H "Authorization: Bearer $SESSION" -H "Content-Type: application/json" \
  -d '{"name":"ci","scopes":["artifact:write"],"expiresInDays":365}' | jq -r .token)
```

5. For each release, upload the jar. The version is in the path only, such as `1.2.3` or `1.3.0-beta.1`.
   `channel` is `release` (the default), `beta` or `alpha`. A `platform` is `spigot`, `paper`, `folia`,
   `fabric`, `forge` or `neoforge`. The newest upload becomes the latest version of its channel.

```bash
curl -sS --fail-with-body -X PUT "$BASE/api/v1/products/example-plugin/versions/1.2.3" \
  -H "Authorization: Bearer $TOKEN" \
  -F channel=release \
  -F changelog="First release." \
  -F 'compatibility=[{"platform":"paper","minecraftVersion":"1.21"}]' \
  -F file=@ExamplePlugin-1.2.3.jar
```

The answer is 201 with `file.sha256` and `file.size_bytes`.

## Errors

The body is `{"error": {"code": "...", "message": "..."}}`.

| Status and code | Fix |
|---|---|
| `401 unauthorized` | The token is wrong, expired or revoked. Sign in again or create a new one. |
| `403 missing_scope` | The token has no `artifact:write`. |
| `403 insufficient_role` | Your role in the organization is below `maintainer`. |
| `400 version_in_body` | Do not send a `version` field. |
| `409 version_exists` | A published version cannot be replaced. Publish a new version. |
| `413 file_too_large`, `507 quota_exceeded` | The jar is over the size limit or the storage quota of the organization. |
| `422 not_a_jar`, `422 wrong_artifact_kind` | The file is no jar, or has no descriptor of the product's `kind`. |

## Verification

```bash
curl -sS "$BASE/api/v1/products/example-plugin/versions/latest?channel=release" | jq -r .version
```

It prints the version you uploaded. For a private product add `-H "Authorization: Bearer $TOKEN"`.
