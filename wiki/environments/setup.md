# Local Setup

[Back to README](../../README.md)

How to build, run and test the server from source.

## Requirements

- **Rust 1.100 or newer**, from [rustup](https://rustup.rs). `Cargo.toml` names the version.
- **A C compiler**, because SQLite and the TLS library are compiled with the server. On Debian and Ubuntu:
  `apt-get install build-essential`.

No database server is needed. The default is SQLite in a file.

## Run

```bash
export JWT_SECRET="$(openssl rand -hex 32)"
cargo run
```

The server listens on `http://localhost:3000`. It makes `dev.sqlite` and `storage/` in the current folder; both
are ignored by git.

The server does not read a `.env` file. To keep your settings in one, copy `.env.example` to `.env`, change
`JWT_SECRET`, and load it into the shell:

```bash
set -a; . ./.env; set +a
cargo run
```

[Environment Variables](env.md) explains every key.

## Commands of the Binary

| Command | What it does |
|---|---|
| `server-axum` | Migrates the database and serves |
| `server-axum healthcheck` | Exits with 0 when the server on `PORT` of this machine is ready |
| `server-axum central-key create\|list\|revoke` | Manages the keys of the [central plugin routes](../information/central-api.md#keys) |

`cargo run --` followed by the same arguments does the same from source.

## Test

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The tests start the server in their own process and need no free port. A test of the database runs on SQLite, and
also on each server one of these variables names. The user in the address must be allowed to create databases.

```bash
export TEST_POSTGRES_URL=postgres://postgres@127.0.0.1:5432/postgres
export TEST_MYSQL_URL=mysql://test:test@127.0.0.1:3306/mysql
export TEST_MARIADB_URL=mysql://test:test@127.0.0.1:3307/mysql
```

Without a variable, the tests of that database do nothing and still pass.

One module on its own: `cargo test --test server news::`.

## Layout

| Path | What is in it |
|---|---|
| `src/main.rs` | Starts, listens and stops |
| `src/app.rs` | Puts the routes together |
| `src/config.rs` | Every environment variable |
| `src/http/` | Request bodies, validation, uploads, errors, `ETag` |
| `src/modules/` | One folder for each part of the API; the plugin families are under `central/` |
| `src/db/` | Statements, the four databases, and the migrations |
| `src/storage/` | Uploaded files |
| `src/cli/` | The `central-key` command |
| `tests/server/` | Tests of the whole server |
