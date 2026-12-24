---
name: server-expressjs-run-server
description: Lets an operator start the MCEngine central server with Docker or Node and set what it needs. Use it when installing, configuring or checking a server-expressjs deployment, including turning on the central plugin routes.
metadata:
  tags: agents/skill plugin/server-expressjs
  updated: "2026-12-24"
---

# Run the MCEngine Central Server

Outcome: the server listens, `GET /health/ready` answers 200, and migrations are applied.

## When to Use

- Installing or reconfiguring `MCEngine/server-expressjs`.

## Prerequisites

- A clone of the repository.
- Docker, or Node 22 or later with npm.

## Settings

The server reads environment variables once at start. A wrong value stops it and names the variable.
It does not read a `.env` file by itself.

| Variable | Default | Meaning |
|---|---|---|
| `JWT_SECRET` | none, required | At least 32 characters. Signs access tokens. |
| `PORT` | `3000` | Listening port. |
| `DATABASE_PROVIDER` | `sqlite` | `sqlite`, `postgresql`, `mysql` or `mariadb`. |
| `DATABASE_URL` | `file:./dev.sqlite` (image: `file:/data/app.sqlite`) | For example `postgres://user:password@host:5432/dbname`. |
| `STORAGE_DIR` | `./storage` (image: `/data/storage`) | Uploaded files. Must be writable. |
| `MCCENTRAL_SERVER_API_KEY` | unset | At least 16 characters. Unset turns every central plugin route off (404). |
| `MCCENTRAL_RATE_LIMIT_PER_MINUTE` | `1200` | Central requests per caller per minute. |
| `MCCENTRAL_WORLD_BUNDLE_MAX_MB` | `1024` | Largest MCRealm world upload. |
| `NEWS_AUTHORS` | empty | Comma separated handles that may write news. |
| `DEMO_ACCOUNT_ENABLED` | `false` | A shared public login. Keep `false` on any real deployment. |

Generate secrets with `openssl rand -hex 32`. Keep them out of git.

## Steps with Docker

The image is built from the clone.

```bash
docker build -t mcengine-server .
docker run -d --name mcengine-server -p 3000:3000 \
  -v mcengine-data:/data \
  -e JWT_SECRET="$JWT_SECRET" \
  -e MCCENTRAL_SERVER_API_KEY="$MCCENTRAL_SERVER_API_KEY" \
  mcengine-server
```

Keep the `/data` volume. It holds the SQLite database and the uploaded files.

## Steps with Node

```bash
npm ci
npm run build
export JWT_SECRET="$(openssl rand -hex 32)"
export MCCENTRAL_SERVER_API_KEY="$(openssl rand -hex 32)"
npm start
```

A new `JWT_SECRET` at each start ends every access token, so store it for a real deployment.

## Behind a Proxy

- Terminate TLS in front of the server. Keys and passwords travel in requests.
- The proxy must not rewrite paths, or signed central requests fail.
- There is no CORS layer. Serve a web panel from the same origin and proxy `/api` to this server.
- Run one instance when uploads use the disk. Rate limits and replay protection are held in memory too.

## Verification

```bash
curl -i http://localhost:3000/health        # the process is up
curl -i http://localhost:3000/health/ready  # the database answers
```

With `MCCENTRAL_SERVER_API_KEY` set, this answers 200 and not 404:

```bash
curl -i -H "Authorization: Bearer $MCCENTRAL_SERVER_API_KEY" http://localhost:3000/v1/professions
```
