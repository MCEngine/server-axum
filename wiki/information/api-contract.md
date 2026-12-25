# API Contract

[Back to README](../../README.md)

Every route under `/api/v1`: who may call it, what it takes and what it answers. `MCEngine/plugin-manager` and
`MCEngine/client-reactjs` are written against this page. The routes the Minecraft plugins store their data with are a
second API with keys of its own: [Central Plugin API](central-api.md).

## Basics

- Bodies are JSON in UTF-8 with `Content-Type: application/json`, except uploads and downloads. Names in a request are
  camelCase and names in an answer are snake_case.
- A JSON body has at most 1 MB, and about half a minute to arrive. A compressed body is not accepted.
- Paths are case-sensitive. A slash at the end does not matter. `HEAD` works wherever `GET` does.
- A JSON answer has an `ETag`. A request with a matching `If-None-Match` answers `304`.
- Every answer has an `X-Request-Id`. A request may bring its own, of up to 128 letters, digits, dots, hyphens and
  underscores.
- A change that breaks a client gets `/api/v2`.

## Signing In

| Kind | Header | For |
|---|---|---|
| Session | `Authorization: Bearer <access token>` | People, in the panel |
| API token | `Authorization: Bearer mcpm_...` | Servers and CI |

An access token is a JWT that lasts `ACCESS_TOKEN_TTL_SECONDS`, 15 minutes by default. The session behind it is
checked on every request, so signing out ends it at once.

A refresh token arrives as the cookie `mcpm_refresh`, which only `/api/v1/auth` gets. Every refresh replaces it, and
the token before it no longer works. When a replaced token comes back more than 30 seconds later, two parties have it:
the answer is `401 refresh_token_reused` and that session ends. The other devices stay signed in. Sooner it is only
refused, because two tabs may refresh at once.

An API token has scopes, and acts as the account that owns it. A token an organization owns acts for that
organization, and still works when the person who made it leaves.

| Scope | Allows |
|---|---|
| `artifact:read` | Downloading what the owner may see, and [external sources](#external-sources) |
| `artifact:write` | Publishing a version |
| `product:write` | Creating a product |
| `fleet:read` | Reading what a server should have |
| `fleet:write` | Registering a server and reporting from it |

In the tables below, *session* means that an API token is refused with `403 session_required`. A scope means a token
with that scope, or a session. *Optional* means that the route works without either, and shows more to a member.

## Errors

```json
{
  "error": {
    "code": "product_slug_cooldown",
    "message": "...",
    "details": { "changed_at": "2026-12-01T10:14:00.000Z", "available_at": "2026-12-31T10:14:00.000Z" }
  }
}
```

A client decides by `code`, which does not change. `message` is for people and may change. `details` is there only
when a code has some.

| Status | When |
|---|---|
| `400` | The request is malformed or a field is wrong: `validation_failed`, `malformed_json`, `incomplete_body`, `invalid_path_parameter`, and codes of single routes |
| `401` | No credential, or one that is wrong, expired or revoked: `unauthorized` |
| `403` | Not allowed: `missing_scope`, `session_required`, `insufficient_role`, `registration_closed`, `wrong_password` |
| `404` | It does not exist, or the caller may not know that it does. A wrong path or method is `route_not_found` |
| `409` | It is taken, already there, or cannot be changed yet |
| `413` | The body or file is too large: `payload_too_large`, `file_too_large`, `source_too_large` |
| `422` | The file is no acceptable jar |
| `429` | Too many tries: `rate_limited`. `Retry-After` has the seconds to wait |
| `500` | A fault of the server: `internal_error`, with `details.request_id` for the log |
| `507` | The storage quota of the organization is used up: `quota_exceeded`, `mirror_quota_exceeded` |

One address may send 20 passwords in a minute, over registering, signing in and changing a password. IPv6 addresses
count by their `/64` network. When too many people sign in at once, a login waits up to 10 seconds and is then refused
the same way. Nothing else under `/api/v1` has a rate limit. Put one in the proxy when the server is public.

## Lists

The lists of products, news and audit events take `?limit=` and `?cursor=` and answer
`{ "data": [...], "next_cursor": "..." }`. Send `next_cursor` as the next `cursor`. It is `null` on the last page.
`limit` is 25 by default and at most 100; for news it is 10 and at most 50. The other lists answer everything at once.

## Accounts

| Method | Route | Auth | Notes |
|---|---|---|---|
| `POST` | `/auth/register` | none | `handle`, `displayName`, `email`, `password`, `deviceLabel?`. Creates a user and signs in: `201` with the body of a login. `403 registration_closed` when the server takes no new accounts |
| `POST` | `/auth/login` | none | `email`, `password`, `deviceLabel?`. `{access_token, expires_in, token_type}` and the refresh cookie. `401 invalid_credentials`, whether or not the address is known |
| `POST` | `/auth/refresh` | refresh cookie | The same answer with a new cookie |
| `POST` | `/auth/logout` | none | `204`. Ends the session of the access token and that of the refresh cookie. One of the two is enough |
| `GET` | `/me` | session | The own account |
| `PUT` | `/me/password` | session | `currentPassword`, `newPassword`. `204`, and every other device is signed out. `403 wrong_password` |
| `GET` | `/me/orgs` | session | The organizations the caller is in, with `role` |
| `GET` | `/me/sessions` | session | The signed-in devices |
| `DELETE` | `/me/sessions/{id}` | session | Signs one device out |
| `GET`, `POST` | `/me/emails` | session | `POST` takes `email` and adds it unverified. `409 email_taken`, or `too_many_emails` with 5 addresses |
| `POST` | `/me/emails/{id}/primary` | session | `400 email_not_verified`: see below |
| `DELETE` | `/me/emails/{id}` | session | `400 email_is_primary` for the primary address |
| `GET` | `/me/audit` | session | The [audit events](#audit) of the own account |
| `GET` | `/accounts/{handle}` | none | The public profile of a user or an organization |
| `PATCH` | `/accounts/{handle}` | session, `admin` | `displayName`, `bio`, `avatarUrl`. `null` clears the last two. The avatar has an `https` address |
| `PUT` | `/accounts/{handle}/handle` | session, `admin` | `handle`. `409 handle_taken`, `handle_reserved`, or `handle_cooldown` for 30 days after a change |

A handle has up to 39 lower case letters, digits and hyphens, with no hyphen at an end and no two in a row. A password
has 12 to 256 characters.

Three things have tables but no routes yet: verifying an email address, resetting a password, and signing in through
another provider. So an added address stays unverified and cannot become the primary one. It also reserves nothing: whoever registers with
it gets it, and it leaves the account that only added it.

## Organizations

| Method | Route | Auth | Notes |
|---|---|---|---|
| `POST` | `/orgs` | session | `handle`, `displayName`. The caller becomes the owner. `409 too_many_orgs` when they own 5 already |
| `GET` | `/orgs/{handle}/members` | session, member | |
| `POST` | `/orgs/{handle}/members` | session, `admin` | `handle` of a user, and `role` |
| `PATCH` | `/orgs/{handle}/members/{user_handle}` | session, `admin` | `role` |
| `DELETE` | `/orgs/{handle}/members/{user_handle}` | session, `admin`, or the member | `400 cannot_remove_owner` for the owner. Everybody else may remove themselves |
| `POST` | `/orgs/{handle}/transfer` | session, `owner` | `handle` of the member who becomes the owner. `409 too_many_orgs` when they own 5 already |
| `GET` | `/orgs/{handle}/settings` | session, `admin` | Tier, storage quota, storage in use, largest file |
| `GET` | `/orgs/{handle}/audit` | session, `admin` | The [audit events](#audit) of the organization |
| `GET`, `POST` | `/orgs/{handle}/tokens` | session, `admin` | [Tokens](#tokens) the organization owns |
| `DELETE` | `/orgs/{handle}/tokens/{id}` | session, `admin` | |

A role includes the ones after it: `owner`, `admin`, `maintainer`, `member`. There is always exactly one owner. For
somebody who is no member, these routes answer `404`.

A new organization has 1 GiB of storage and files of up to 32 MiB.

## Tokens

| Method | Route | Auth | Notes |
|---|---|---|---|
| `GET` | `/tokens` | session | The tokens of the caller, without the secrets |
| `POST` | `/tokens` | session | `name`, `scopes`, `expiresInDays?` (1 to 3650), `ownerAccountId?` |
| `DELETE` | `/tokens/{id}` | session | Works at once |

**The answer of the `POST` is the only one with `token`.** The server keeps its digest and cannot show it again.
`ownerAccountId` is the caller or an organization where the caller is `admin`. `created_by` says who made a token.

## Audit

`GET /me/audit`, `GET /orgs/{handle}/audit` and `GET /fleet/servers/{id}/events` are [lists](#lists), newest first. An
entry has `id`, `action`, `created_at` and what it was about. `actor` is `user`, `token` or `system`.

## Products

| Method | Route | Auth | Notes |
|---|---|---|---|
| `GET` | `/products` | none | The public products, newest first. `?kind=` filters |
| `POST` | `/products` | `product:write`, `maintainer` | `slug`, `orgHandle`, `name`, `summary`, `kind`, and optional `description`, `repoUrl`, `homepageUrl`, `license`, `visibility` |
| `GET` | `/products/{id}` | optional | `{id}` is the id or the slug, here and below |
| `PATCH` | `/products/{id}` | session, `maintainer` | Everything but the slug |
| `PUT` | `/products/{id}/slug` | session, `admin` | `slug`. `409 product_slug_taken`, `product_slug_reserved`, or `product_slug_cooldown` for 30 days after a change |
| `DELETE` | `/products/{id}` | session, `admin` | The body repeats `slug`, or `400 confirmation_mismatch`. Deletes every version and gives the storage back. The slug stays taken |
| `GET` | `/products/{id}/versions` | optional | Every version, the highest first |
| `GET` | `/products/{id}/versions/latest` | optional | The latest of `?channel=`, `release` by default |
| `PUT` | `/products/{id}/versions/{version}` | `artifact:write`, `maintainer` | [Publishes](#publishing) |
| `GET` | `/products/{id}/versions/{version}` | optional | |
| `GET` | `/products/{id}/versions/{version}/download` | see [Downloading](#downloading) | |
| `DELETE` | `/products/{id}/versions/{version}` | session, `maintainer` | Gives the storage back. The version published before it becomes the latest of its channel |

`kind` is `bukkit_plugin`, `mod_client` or `mod_server`. A slug has 2 to 64 characters with the rules of a handle, and
is unique on the whole server. A field without a value, such as `repo_url`, is left out of an answer.

| `visibility` | In the list | Page | Download |
|---|---|---|---|
| `public` | yes | anybody | anybody |
| `unlisted` | no | anybody with the address | any credential with `artifact:read` |
| `private` | no | members, a token with `artifact:read` | members, with `artifact:read` |

To everybody else a private product is `404`.

### Publishing

`PUT /products/{id}/versions/{version}` takes `multipart/form-data` with exactly one file, and the optional fields
`channel` (`release`, `beta` or `alpha`), `changelog`, and `compatibility`, a JSON text such as
`[{"platform":"paper","minecraftVersion":"1.21"}]`. It answers `201` with the version.

A version is digits and dots, with an optional `v` in front and an optional suffix, such as `1.10.0` or `1.3.0-beta.1`,
in at most 64 characters. It is named by the path alone: a `version` field is `400 version_in_body`, so that a script
that updated only one of the two does not publish under the wrong number.

A published version never changes: a second upload is `409 version_exists`. The newest upload becomes the latest version
of its channel.

What the jar has to pass, with the codes, is in [Artifact Upload](../security/artifact-upload.md).

### Downloading

The answer streams the jar with `Content-Length` and:

```
X-Artifact-SHA256: <64 hex characters>
X-Artifact-Size: <bytes>
```

A client compares the checksum before it puts the file anywhere. A registered Minecraft server adds `?server=<id>` so
that the download is in its events. `latest` is no version here; read the latest version first.

## Fleet

| Method | Route | Auth | Notes |
|---|---|---|---|
| `POST` | `/fleet/servers` | `fleet:write` | `name`, `serverUrl?`. `201` with `server_key`, only this once. `409 server_url_taken` |
| `GET` | `/fleet/servers` | session | The servers of the caller |
| `GET` | `/fleet/servers/{id}` | session | With the plugins, and `drifted` where installed and wanted differ |
| `PATCH` | `/fleet/servers/{id}` | session | `name`, `serverUrl` |
| `DELETE` | `/fleet/servers/{id}` | session | |
| `POST` | `/fleet/servers/{id}/plugins` | `fleet:write` | The report of what is installed |
| `PUT` | `/fleet/servers/{id}/plugins/{plugin_id}` | session | `version` and `product`, each may be `null`. What should be installed |
| `DELETE` | `/fleet/servers/{id}/plugins/{plugin_id}` | session | Asks the server to delete the plugin |
| `GET` | `/fleet/servers/{id}/desired` | `fleet:read` | What the server has to do |
| `POST` | `/fleet/servers/{id}/events` | `fleet:write` | `pluginId`, `state`, `error?`. What came of it |
| `GET` | `/fleet/servers/{id}/events` | session | The [events](#audit) of the server |

A report is `{platform, mcVersion, agentVersion, plugins: [{pluginId, version, sha256?, productId?}]}`. It replaces the
report before it, so a plugin that is not in it is gone. What the panel asked for stays: wanted versions and pending
deletions. `state` is `installed`, `pending_update`, `pending_delete` or `failed`.

`GET /fleet/servers/{id}/desired` answers:

```json
{
  "actions": [
    {
      "action": "update",
      "plugin_id": "Essentials",
      "product_id": "01J8ZK...",
      "from_version": "2.19.0",
      "to_version": "2.20.1",
      "download_url": "/api/v1/products/01J8ZK.../versions/2.20.1/download",
      "sha256": "9f86d0...",
      "size_bytes": 4194304
    },
    { "action": "delete", "plugin_id": "OldPlugin" }
  ],
  "poll_after_seconds": 300
}
```

A wanted install stays until the server reports the plugin.

`action` is `install`, `update` or `delete`. A server never gets an older version than it has. It asks again after
`poll_after_seconds`.

## External Sources

The server fetches a jar from another site, checks it like an upload, and serves it with its checksum. A Minecraft
server so downloads from one trusted place only.

| Method | Route | Auth | Notes |
|---|---|---|---|
| `POST` | `/sources/resolve` | `artifact:read` | `sourceType`, `sourceRef`, `kind?` (`bukkit_plugin` by default), `serverId?`. `201` with the source, its checksum and `download_url` |
| `GET` | `/sources/{id}` | `artifact:read` | |
| `GET` | `/sources/{id}/download` | `artifact:read` | |

| `sourceType` | `sourceRef` | Works |
|---|---|---|
| `spigotmc` | The number of the resource | yes |
| `direct_url` | An `https` address of a jar | yes |
| `modrinth` | Slug or id of the project | no, `422 not_a_jar` |
| `hangar` | `owner/slug` | no, `422 not_a_jar` |
| `github_release` | `owner/repo@tag` | no, `422 not_a_jar` |

The last three fetch the description of a release and not its jar. Use `direct_url` with the address of the file. A
source is deleted after 24 hours; resolve it again. The limits and codes are in
[Fetching External Sources](../security/external-fetch.md).

## News

| Method | Route | Auth | Notes |
|---|---|---|---|
| `GET` | `/news` | none | Newest first |
| `GET` | `/news/{id}` | optional | |
| `POST` | `/news` | session, in `NEWS_AUTHORS` | `title`, `summary`, `body`. `403 not_a_news_author` |
| `PATCH` | `/news/{id}` | session, the author in `NEWS_AUTHORS` | `title`, `summary`, `body`, `hidden`. Others in `NEWS_AUTHORS` may send only `"hidden": true`. `403 not_a_news_author`, `not_the_author` |
| `DELETE` | `/news/{id}` | session, the author in `NEWS_AUTHORS` | |

`body` is Markdown and stored as written, so whoever shows it has to make it safe. A hidden article is not in the list
and is `404`, except for its author and the others in `NEWS_AUTHORS`.

## Meta and Health

`GET /api/v1/meta` answers `{"demo_account": null}`, or the email address and the password of the
[demo account](../environments/env.md#demo-account) when it is on.

`GET /health` and `GET /health/ready` are outside `/api/v1` and need no credential:
[Deployment](../environments/deployment.md#health).
