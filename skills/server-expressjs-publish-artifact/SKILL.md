---
name: server-expressjs-publish-artifact
description: Lets a developer or CI job publish a plugin or mod jar to server-expressjs, from creating the organization to uploading a version. Use it when releasing a jar to the central artifact catalogue.
metadata:
  tags: agents/skill plugin/server-expressjs
  updated: "2026-12-24"
---

# Publish an Artifact

Outcome: a version of a product is stored and can be downloaded.

## When to Use

- A jar should be released to the catalogue, by hand or from CI.

## Prerequisites

- The server address. The examples use `BASE=http://localhost:3000`. Use HTTPS for a real server.
- `curl` and `jq`.

## Steps

One time, for a new publisher:

1. Register (password of 12 characters or more). An existing account uses `POST /api/v1/auth/login` with
   `{"email": "...", "password": "..."}`.

```bash
curl -s -X POST "$BASE/api/v1/auth/register" -H "Content-Type: application/json" \
  -d "{\"handle\":\"alice\",\"displayName\":\"Alice\",\"email\":\"alice@example.com\",\"password\":\"$PASSWORD\"}"

SESSION=$(curl -s -X POST "$BASE/api/v1/auth/login" -H "Content-Type: application/json" \
  -d "{\"email\":\"alice@example.com\",\"password\":\"$PASSWORD\"}" | jq -r .access_token)
```

2. Create an organization. Products belong to organizations.

```bash
curl -s -X POST "$BASE/api/v1/orgs" -H "Authorization: Bearer $SESSION" \
  -H "Content-Type: application/json" -d '{"handle":"example-org","displayName":"Example Org"}'
```

3. Create the product. `slug` is unique on the server (lower case, digits, hyphens). `kind` is
   `bukkit_plugin`, `mod_client` or `mod_server`. `visibility` is `public`, `unlisted` or `private`.

```bash
curl -s -X POST "$BASE/api/v1/products" -H "Authorization: Bearer $SESSION" \
  -H "Content-Type: application/json" \
  -d '{"slug":"example-plugin","orgHandle":"example-org","name":"Example Plugin","summary":"Does one thing.","kind":"bukkit_plugin","visibility":"public"}'
```

4. For CI, create an organization token. It is shown once. Store it as a CI secret.

```bash
curl -s -X POST "$BASE/api/v1/orgs/example-org/tokens" -H "Authorization: Bearer $SESSION" \
  -H "Content-Type: application/json" -d '{"name":"ci","scopes":["artifact:write"],"expiresInDays":365}' | jq -r .token
```

For each release:

5. Upload the jar. The version is in the path only, such as `1.2.3` or `1.3.0-beta.1`. `channel` is
   `release`, `beta` or `alpha`. `platform` in `compatibility` is `spigot`, `paper`, `folia`, `fabric`,
   `forge` or `neoforge`.

```bash
curl -s -X PUT "$BASE/api/v1/products/example-plugin/versions/1.2.3" \
  -H "Authorization: Bearer $TOKEN" \
  -F channel=release \
  -F changelog="First release." \
  -F 'compatibility=[{"platform":"paper","minecraftVersion":"1.21"}]' \
  -F file=@ExamplePlugin-1.2.3.jar
```

The answer is 201 with `file.sha256` and `file.size_bytes`.

## Errors

The body is `{"error": {"code": "...", "message": "..."}}`.

- A published version cannot be replaced (409). Publish a new version.
- `400 version_in_body`: do not send a `version` field.
- 401 or 403: the token is wrong, lacks `artifact:write`, or your role is below `maintainer`.
- 413 or 507: the file is over the organization's size limit or storage quota.

## Verification

```bash
curl -s "$BASE/api/v1/products/example-plugin/versions/latest?channel=release" | jq .version
```

It prints the version you uploaded. For a private product add `-H "Authorization: Bearer $TOKEN"` with a
token that may read it.
