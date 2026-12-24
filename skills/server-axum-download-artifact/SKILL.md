---
name: server-axum-download-artifact
description: Lets a game server or script download a jar from server-axum and check its SHA-256. Use it when installing or updating a plugin from the central artifact catalogue.
metadata:
  tags: agents/skill plugin/server-axum
  updated: "2026-12-24"
---

# Download an Artifact

Outcome: the wanted jar is on disk and its checksum matches.

## When to Use

- A script or game server installs or updates a jar from the catalogue.

## Prerequisites

- The server address. The examples use `BASE=http://localhost:3000`. Use HTTPS for a real server.
- The slug or id of the product.
- For a product that is not public: an API token with the scope `artifact:read`. For a private product
  the token must belong to the organization or to one of its members. An organization admin who is signed
  in creates one with `POST /api/v1/orgs/{org}/tokens` and `{"name":"server","scopes":["artifact:read"]}`.
- `bash`, `curl`, `jq` and `sha256sum`.

## Steps

Set `TOKEN` only for a product that is not public, then run:

```bash
set -euo pipefail
PRODUCT=example-plugin
AUTH=()
if [ -n "${TOKEN:-}" ]; then AUTH=(-H "Authorization: Bearer $TOKEN"); fi

info=$(curl -fsS "${AUTH[@]}" "$BASE/api/v1/products/$PRODUCT/versions/latest?channel=release")
version=$(jq -r .version <<<"$info")
sha=$(jq -r .file.sha256 <<<"$info")

curl -fsS "${AUTH[@]}" -o plugin.jar.part "$BASE/api/v1/products/$PRODUCT/versions/$version/download"
echo "$sha  plugin.jar.part" | sha256sum -c -
mv plugin.jar.part "$PRODUCT-$version.jar"
```

Never load a jar whose checksum does not match. The download also sends `X-Artifact-SHA256` and
`X-Artifact-Size`.

`channel` is `release`, `beta` or `alpha`. `GET /api/v1/products/{product}/versions` lists every version
with its checksum and `compatibility`. The word `latest` works for reading a version, not for `/download`.

## Errors

| Status and code | Meaning |
|---|---|
| `404 product_not_found` | No such product, or a private one the token may not see. |
| `404 version_not_found` | No such version, or none in this channel. |
| `401 artifact_read_required` | The product is `unlisted`. Send a token. |
| `403 missing_scope` | The token has no `artifact:read`. |

## Verification

The script prints `plugin.jar.part: OK`, and the jar has its final name.
