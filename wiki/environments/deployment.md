# Deployment

[Back to README](../../README.md)

How the server runs as a container, and what a platform or a proxy in front of it has to do. The commands to build
and start it are in [Run the server](../../skills/server-axum-run-server/SKILL.md). The settings are in
[Environment Variables](env.md).

## The Image

`Dockerfile` has two stages. The first compiles the binary with the versions of `Cargo.lock`. The second is a small
Debian with the binary and the CA certificates, and nothing else.

The image sets `NODE_ENV=production`, `PORT=3000`, `STORAGE_DIR=/data/storage` and
`DATABASE_URL=file:/data/app.sqlite`. Only `JWT_SECRET` is left for you.

## The Volume

| Path | What | When |
|---|---|---|
| `/data/storage` | Every uploaded file | Always |
| `/data/app.sqlite` | The database | With `DATABASE_PROVIDER=sqlite` |

Without a volume at `/data` this is gone with the container. Back up both together.

The server runs as uid 1000. Some platforms mount a disk that belongs to `root`; the server then stops at start with
`STORAGE_DIR is not writable` and the path. Give the mount to uid 1000. Keep relative paths out of `STORAGE_DIR` and
`DATABASE_URL` in a container, because the working folder is not writable.

With another database only the uploaded files are on the volume:

```bash
docker run -d --name server-axum -p 3000:3000 -v server-axum-data:/data \
  -e JWT_SECRET \
  -e DATABASE_PROVIDER=postgresql \
  -e DATABASE_URL=postgres://mcpm:secret@db:5432/mcpm \
  server-axum:1.10.0
```

### A Database on Another Machine

Without a word about it, the connection is encrypted when the database can do it, and **nobody checks that it is the
right database**. The server logs a warning at start. Add to `DATABASE_URL`:

| Database | Add | Certificate of a private authority |
|---|---|---|
| PostgreSQL | `?sslmode=verify-full` | `&sslrootcert=/path/ca.pem` |
| MySQL, MariaDB | `?ssl-mode=VERIFY_IDENTITY` | `&ssl-ca=/path/ca.pem` |

`sslmode=require` and `ssl-mode=REQUIRED` encrypt always but check no certificate. In a private network you trust,
such as the one between two containers, `sslmode=prefer` or `ssl-mode=PREFERRED` ends the warning.

The key exchange is post-quantum (X25519MLKEM768) when the database runs on OpenSSL 3.5 or newer; otherwise it is
X25519. The server does not send a MySQL password over a connection without TLS. An account with
`caching_sha2_password`, the default of MySQL 8, needs TLS then.

## Migrations

The server applies missing migrations at each start, before it listens. There is no separate step. Several servers
that start at once wait for each other.

## Health

| Route | Checks | For |
|---|---|---|
| `GET /health` | Nothing | Liveness: restart the server when this fails |
| `GET /health/ready` | The database | Readiness: send no traffic while this fails |

Do not use readiness for restarts. A restart does not bring a database back.

The `HEALTHCHECK` of the image runs `server-axum healthcheck`, which asks for readiness:

```bash
docker inspect --format '{{.State.Health.Status}}' server-axum
```

## Stopping

`SIGTERM` stops new connections and lets open requests finish. After 10 seconds the server ends anyway. The binary is
the first process of the container and gets the signal itself.

## Behind a Proxy

- **HTTPS ends at the proxy.** The server speaks plain HTTP/1.1. Turn on TLS 1.3 with the group `X25519MLKEM768`, so
  that recorded traffic stays secret from a later quantum computer. nginx and HAProxy have it with OpenSSL 3.5, Caddy
  and Cloudflare by default.
- **Do not open the port of the server itself to the internet.** The server gives a body 30 seconds and one more for
  each megabyte, but it has no limit for a client that sends its headers slowly or opens thousands of connections.
  The proxy has to end those.
- **Paths go through unchanged.** Signed central requests cover the path and the query.
- **`TRUSTED_PROXY_HOPS` is the number of proxies that append to `X-Forwarded-For`**, usually 1, and 2 with a CDN in
  front of your own proxy. The server counts from the right, so it does not matter what a client writes into the
  header itself. The address is used for sessions, the audit log and the limit on logins. With the default of 0
  every client behind the proxy counts as one, and they share that limit.
- **Large bodies.** Allow the largest jar, 64 MB for the central plugin routes, and `MCCENTRAL_WORLD_BUNDLE_MAX_MB` for
  MCRealm.

### One Origin for the Panel

The web panel and `/api` must have the same origin. The server has no CORS layer, so a browser stops a request from
another origin before it is sent, and the server logs nothing. Its refresh cookie is `SameSite=Lax`, which a browser
does not send to another site.

The image of the panel serves the panel and passes `/api` on:

```yaml
services:
  server:
    image: server-axum:1.10.0
    environment:
      JWT_SECRET: ${JWT_SECRET:?set me}
      TRUSTED_PROXY_HOPS: 1
      # NODE_ENV: development   # only to try the panel without HTTPS
    volumes:
      - server-axum-data:/data

  panel:
    image: client-reactjs   # built from MCEngine/client-reactjs
    environment:
      API_UPSTREAM: server:3000
    ports:
      - '8080:8080'
    depends_on:
      server:
        condition: service_healthy

volumes:
  server-axum-data:
```

Publish a port of the server too when game servers or CI call it.

## More Than One Instance

Run one. Uploaded files are on the local disk, and the rate limit, the replay protection of signed requests and the
index of mirrored artifacts are in memory. A second instance knows nothing of them.

## Platforms That Build the Image

Render, Railway, Fly and similar build this Dockerfile and run it. Set `JWT_SECRET`, attach a disk at `/data`, and let
the platform set `PORT`. On Render a free web service cannot receive private network traffic, so the `API_UPSTREAM` of
the panel has to be the public address of this server.
