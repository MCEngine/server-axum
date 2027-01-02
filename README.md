# server-axum

The central server of the MCEngine Minecraft plugins, written in Rust with axum. It is one binary,
`server-axum`, with two APIs:

- `/api/v1` for MCPluginManager: accounts and organizations, a catalogue of plugin and mod jars, scoped API
  tokens, and the wanted plugins of each registered Minecraft server.
- The central plugin routes: storage for the MCEngine plugins, so that all servers of a network share the
  data. They are off until you set a key.

[Project Overview](wiki/information/overview.md) explains who calls it and what it keeps.

## Run

With Docker, in a clone of this repository:

```bash
docker build -t server-axum:1.17.0 .
docker run -d --name server-axum -p 3000:3000 -v server-axum-data:/data \
  -e JWT_SECRET="$(openssl rand -hex 32)" server-axum:1.17.0
```

Or with Rust 1.100 or newer and a C compiler:

```bash
cargo build --release --locked
JWT_SECRET="$(openssl rand -hex 32)" ./target/release/server-axum
```

`curl http://localhost:3000/health/ready` answers 200 when it runs. Keep the `JWT_SECRET` of a real
deployment. [Run the server](skills/server-axum-run-server/SKILL.md) has the settings and the way to turn on
the central plugin routes.

## Storage

- Data: SQLite in a file by default, or PostgreSQL, MySQL or MariaDB. The server migrates the database at
  start, also one of `server-expressjs` 0.8.2.
- Uploaded files: a folder on disk.

## Documentation

| Page | What it answers |
|---|---|
| [Local Setup](wiki/environments/setup.md) | How to build, run and test a change |
| [Environment Variables](wiki/environments/env.md) | Every setting |
| [Deployment](wiki/environments/deployment.md) | The container, its volume, health checks and proxies |
| [API Contract](wiki/information/api-contract.md) | Every `/api/v1` route |
| [Central Plugin API](wiki/information/central-api.md) | The routes the plugins call, one page per plugin |
| [Data Model](wiki/information/data-model.md) | Every table |
| [Artifact Upload](wiki/security/artifact-upload.md) | How uploads are kept safe |
| [Fetching External Sources](wiki/security/external-fetch.md) | How outgoing requests are kept safe |
| [Changelog of 1.1.0](wiki/logs/1/1/0/CHANGELOG.md) | What changed, and how to upgrade |

Skills for using the server, each complete in one file:

- [Run the server](skills/server-axum-run-server/SKILL.md)
- [Call the central API](skills/server-axum-call-central-api/SKILL.md)
- [Manage central keys](skills/server-axum-manage-central-keys/SKILL.md)
- [Publish an artifact](skills/server-axum-publish-artifact/SKILL.md)
- [Download an artifact](skills/server-axum-download-artifact/SKILL.md)

## Checks

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

[Local Setup](wiki/environments/setup.md#test) says how to run the tests on the other databases. AI agents
start at [`AGENTS.md`](AGENTS.md).

## License

[MIT](LICENSE)
