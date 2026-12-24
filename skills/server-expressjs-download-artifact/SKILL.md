---
name: server-expressjs-download-artifact
description: Lets a game server or script download a jar from server-expressjs and check its SHA-256. Use it when installing or updating a plugin from the central artifact catalogue.
metadata:
  tags: agents/skill plugin/server-expressjs
  updated: "2026-12-24"
---

# Download an Artifact

Outcome: the wanted jar is on disk and its checksum matches.

## When to Use

- A script or game server installs or updates a jar from the catalogue.

## Prerequisites

- The server address. The examples use `BASE=http://localhost:3000`. Use HTTPS for a real server.
- The product slug.
- For a product that is not public: a token with `artifact:read` whose owner is a member of the
  organization, or the organization itself. An organization admin creates one with
  `POST /api/v1/orgs/{org}/tokens` and `{"name":"server","scopes":["artifact:read"]}`.
- `curl`, `jq` and `sha256sum`.

## Steps

```bash
set -euo pipefail
AUTH=()                      # public product
# AUTH=(-H "Authorization: Bearer $TOKEN")   # any other product

info=$(curl -fsS "${AUTH[@]}" "$BASE/api/v1/products/example-plugin/versions/latest?channel=release")
version=$(jq -r .version <<<"$info")
sha=$(jq -r .file.sha256 <<<"$info")

curl -fsS "${AUTH[@]}" -o plugin.jar.part \
  "$BASE/api/v1/products/example-plugin/versions/$version/download"
echo "$sha  plugin.jar.part" | sha256sum -c -
mv plugin.jar.part "example-plugin-$version.jar"
```

Never load a jar whose checksum does not match. The download also sends `X-Artifact-SHA256` and
`X-Artifact-Size`.

`GET /api/v1/products/{slug}/versions` lists every version. `channel` is `release`, `beta` or `alpha`.

## Errors

- `404`: no such product or version. A private product answers 404 to anyone outside its organization.
- `401 artifact_read_required`: an unlisted product needs a token.

## Verification

The script ends with `plugin.jar.part: OK` and the jar exists.
