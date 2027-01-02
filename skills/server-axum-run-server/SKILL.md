---
name: server-axum-run-server
description: Lets an operator start the MCEngine central server with Docker or as a binary and set what it needs. Use it when installing, configuring, upgrading or checking a server-axum deployment, including turning on the central plugin routes.
metadata:
  tags: agents/skill plugin/server-axum
  updated: "2026-12-25"
---

# Run the MCEngine Central Server

Outcome: the server listens, `GET /health/ready` answers 200, and the database is migrated.

## When to Use

- Installing, reconfiguring or upgrading `MCEngine/server-axum`.

## Prerequisites

- A clone of `https://github.com/MCEngine/server-axum`.
- Docker, or Rust 1.100 or newer with a C compiler.
- `curl` and `openssl` for the commands below.

## Settings

The server reads environment variables once at start. A wrong value stops it with the name of every
wrong variable. It does not read a `.env` file by itself.

| Variable | Default | Meaning |
|---|---|---|
| `JWT_SECRET` | none, required | At least 32 characters. Signs access tokens. |
| `NODE_ENV` | `production` | The sign-in cookie is sent over HTTPS only. Set `development` to try a panel on plain HTTP. |
| `TRUSTED_PROXY_HOPS` | `0` | How many proxies append to `X-Forwarded-For`. Behind one proxy set `1`, or all clients share one limit on logins. |
| `REGISTRATION_ENABLED` | `true` | `false` stops strangers from making accounts. |
| `PORT` | `3000` | Listening port. |
| `LOG_LEVEL` | `info` | `debug`, `info`, `warn`, `error` or `silent`. |
| `DATABASE_PROVIDER` | `sqlite` | `sqlite`, `postgresql`, `mysql` or `mariadb`. |
| `DATABASE_URL` | `file:./dev.sqlite` (image: `file:/data/app.sqlite`) | For example `postgres://user:password@host:5432/dbname` or `mysql://user:password@host:3306/dbname`. For a remote database add `?sslmode=verify-full` (PostgreSQL) or `?ssl-mode=VERIFY_IDENTITY` (MySQL, MariaDB). |
| `STORAGE_DIR` | `./storage` (image: `/data/storage`) | Uploaded files. Must be writable. |
| `MCCENTRAL_SERVER_API_KEY` | unset | At least 32 characters. The master key, which opens every central plugin route. Without it only issued keys do. |
| `MCCENTRAL_RATE_LIMIT_PER_MINUTE` | `60` | Questions to the central brain and log searches of one key in a minute. Nothing else is counted. |
| `MCCENTRAL_WORLD_BUNDLE_MAX_MB` | `1024` | Largest MCRealm world upload. |
| `NEWS_AUTHORS` | empty | Comma separated ids of the accounts that may write news. `GET /api/v1/accounts/{handle}` shows an id. |
| `DEMO_ACCOUNT_ENABLED` | `false` | A shared public login. Keep `false` on any real deployment. |

## Steps

1. Make the two secrets once and store them outside git. A new `JWT_SECRET` ends every access token.

```bash
export JWT_SECRET="$(openssl rand -hex 32)"
export MCCENTRAL_SERVER_API_KEY="$(openssl rand -hex 32)"
```

2. Start it with Docker, in the clone:

```bash
docker build -t server-axum:1.12.0 .
docker run -d --name server-axum -p 3000:3000 \
  -v server-axum-data:/data \
  -e JWT_SECRET -e MCCENTRAL_SERVER_API_KEY \
  server-axum:1.12.0
```

Keep the `/data` volume. It holds the SQLite database and the uploaded files. The server runs as uid 1000,
so a directory you mount at `/data` must be writable for that user.

3. Or start it without Docker, in the clone:

```bash
cargo build --release --locked
./target/release/server-axum
```

The binary needs no other file. The SQLite file and the storage folder are made in the current folder
unless `DATABASE_URL` and `STORAGE_DIR` say otherwise.

`SIGTERM` or Ctrl+C stops the server after the open requests, or after 10 seconds.

## Behind a Proxy

- End TLS in front of the server. Keys and passwords travel in requests.
- The proxy must not rewrite paths, or signed central requests fail.
- Set `TRUSTED_PROXY_HOPS` to the number of proxies. What a client writes into `X-Forwarded-For` is then ignored.
- Do not open the port of the server to the internet. The proxy ends slow and idle connections, the server does not.
- Allow bodies of 64 MB for the central plugin routes.
- There is no CORS layer. Serve a web panel from the same origin and proxy `/api` to this server.
- Run one instance. Uploads on disk, rate limits and replay protection are not shared.

## Upgrade

Back up the database and the storage folder, then start the new version with the same settings and data.
It migrates the database at start. A database of `server-expressjs` 0.8.2 is taken over the same way.

## Errors at Start

| Message | Fix |
|---|---|
| `Invalid environment configuration:` | Correct the variables listed under it. |
| `STORAGE_DIR is not writable: ...` | Give the folder to the user of the server, uid 1000 in the image. |
| `The directory DATABASE_URL points into is not writable: ...` | The same for the folder of the SQLite file. |

## Verification

```bash
curl -i http://localhost:3000/health        # 200, the process is up
curl -i http://localhost:3000/health/ready  # 200, the database answers
curl -i -H "Authorization: Bearer $MCCENTRAL_SERVER_API_KEY" http://localhost:3000/v1/professions
```

The last one answers 200 and `[]` on a new server. A 401 means `MCCENTRAL_SERVER_API_KEY` is another one or
not set.
