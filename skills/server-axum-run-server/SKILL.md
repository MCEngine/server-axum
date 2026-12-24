---
name: server-axum-run-server
description: Lets an operator start the MCEngine central server with Docker or as a binary and set what it needs. Use it when installing, configuring, upgrading or checking a server-axum deployment, including turning on the central plugin routes.
metadata:
  tags: agents/skill plugin/server-axum
  updated: "2026-12-24"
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
| `NODE_ENV` | `development` (image: `production`) | Set `production` behind HTTPS. The sign-in cookie is then sent over HTTPS only. |
| `PORT` | `3000` | Listening port. |
| `LOG_LEVEL` | `info` | `debug`, `info`, `warn`, `error` or `silent`. |
| `DATABASE_PROVIDER` | `sqlite` | `sqlite`, `postgresql`, `mysql` or `mariadb`. |
| `DATABASE_URL` | `file:./dev.sqlite` (image: `file:/data/app.sqlite`) | For example `postgres://user:password@host:5432/dbname` or `mysql://user:password@host:3306/dbname`. |
| `STORAGE_DIR` | `./storage` (image: `/data/storage`) | Uploaded files. Must be writable. |
| `MCCENTRAL_SERVER_API_KEY` | unset | At least 16 characters. Without it every central plugin route answers 404. |
| `MCCENTRAL_RATE_LIMIT_PER_MINUTE` | `1200` | Central requests of one caller in a minute. |
| `MCCENTRAL_WORLD_BUNDLE_MAX_MB` | `1024` | Largest MCRealm world upload. |
| `NEWS_AUTHORS` | empty | Comma separated handles that may write news. |
| `DEMO_ACCOUNT_ENABLED` | `false` | A shared public login. Keep `false` on any real deployment. |

## Steps

1. Make the two secrets once and store them outside git. A new `JWT_SECRET` ends every access token.

```bash
export JWT_SECRET="$(openssl rand -hex 32)"
export MCCENTRAL_SERVER_API_KEY="$(openssl rand -hex 32)"
```

2. Start it with Docker, in the clone:

```bash
docker build -t server-axum:1.0.0 .
docker run -d --name server-axum -p 3000:3000 \
  -v server-axum-data:/data \
  -e JWT_SECRET -e MCCENTRAL_SERVER_API_KEY \
  server-axum:1.0.0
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
- Let the proxy set `X-Forwarded-For` itself and drop the one of the client. The server believes it.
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

The last one answers 200 and `[]` on a new server. A 404 means `MCCENTRAL_SERVER_API_KEY` is not set.
