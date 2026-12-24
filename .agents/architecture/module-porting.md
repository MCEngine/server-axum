---
name: Module Porting
description: Temporary guide for porting the remaining TypeScript modules in legacy-ts to Rust, with the conventions for repositories, routes, validation and tests.
tags:
  - agents/domain
  - area/architecture
related:
  - "[[app-structure]]"
  - "[[persistence-rules]]"
  - "[[testing-rules]]"
source-paths:
  - src/modules/
  - tests/server/
  - legacy-ts/
updated: 2026-12-24
---

# Module Porting

Delete this file with `legacy-ts/` when every module is ported.

The Rust server answers byte for byte what `legacy-ts/` answers: same paths, status codes, error codes, messages, fields and field order. Read the TypeScript module and its tests first, then write the Rust one by the shape of `src/modules/news/`, the complete example: `repository.rs`, `service.rs`, `routes.rs`, `mod.rs`, and its tests in `tests/server/news.rs`.

## What each task touches

- Its own `src/modules/{name}/` or `src/modules/central/{name}/`, and its own `tests/server/{name}.rs`. Every module has a wired stub whose `routes()` is empty, and every test file exists and is listed in `main.rs`. No other file has to change, so tasks run side by side.
- Leave `Cargo.toml`, `src/app.rs`, `src/db/migrations/` and the shared code alone. When something shared is missing or wrong, make the smallest change in a commit of its own and say so in the report.
- `central/access/` and `central/universe/` have no routes of their own. They are functions that `mcmultiverse` and `mcrealm` call, so one task ports all four. `brain` searches the log of `mclog`, so one task ports both.
- The services of `auth`, `identity` and `audit` exist. What is left there are the routes, and for `auth` the refresh cookie `mcpm_refresh` (`HttpOnly; SameSite=Lax; Path=/api/v1/auth; Max-Age=2592000`, and `Secure` when `config.is_production()`).

## Services and routes

- A service is `#[derive(Clone)] pub struct NewsService { app: AppState }` with `impl FromRef<AppState>`. A handler takes it as `State(news): State<NewsService>`. `AppState` holds `config`, `logger`, `clock`, `db`, `storage` and `internet`; `app.now()` is the only clock.
- `mod.rs` exposes `pub fn routes() -> Router<AppState>` with paths relative to the prefix (`/api/v1`, or the prefix of the central family). Path parameters are written `{id}`.
- Handlers return `Result<Response>` or `Result<Json<Value>>` from `crate::error`. Order of extractors: `State`s, the actor, `Params`, `RequestContext`, then `Query` or `JsonBody`.
- Actor extractors in `modules::auth`: `Session(actor)` for a signed-in person (401, or 403 `session_required` for a token), `AnyActor(actor)` for a person or a token, `MaybeActor` for a public route with `.person()`. `requireScope(X)` of the TypeScript is `AnyActor` and `actor.require_scope(Scope::X)?` as the first line. Central routes need none: the guard in `central/mod.rs` runs before them.
- Raise only `Error` constructors: `Error::not_found("news_not_found", "No such news item.")`, `.with(json!({...}))` for details. A database error converts with `?` into a bare `internal_error`. No `unwrap`, `expect` or panicking index in a request path.
- Build answers with `json!` in the field order of the TypeScript, which is kept. A `Timestamp` serializes as the TypeScript did. An `f64` goes through `util::js::json_number`, so `1.0` is written `1`.
- A handler with several writes that belong together runs them in a transaction, also where the TypeScript did not.
- Audit events are recorded in routes with `AuditService::record`, which never fails.
- Uploads: `read_multipart(request, max_file_bytes)`. Streams to storage: `Storage::put_stream`. A central upload checks its bytes against the header `CONTENT_SHA256_HEADER`, because the guard only saw the declared hash.

## Validation

Read every field, then `finish()?`, then use the values. The issues are those of zod, in the order the fields are read:

```rust
let mut fields = body.fields();
let title = fields.text("title").trim().min(1).max(200).required();
let note = fields.text("note").max(500).patch(); // Option<Option<String>>: absent, null, or a text
let limit = fields.query_int("limit").min(1).max(50).default(10); // query.fields()
fields.strict(); // for `strictObject` and `.strict()`
fields.finish()?;
```

- Ends of a field: `required`, `optional` (absent only), `nullable` (null only), `nullish` (both), `patch`, `default`.
- Kinds: `text`, `int`, `number`, `boolean`, `choice`, `query_int`, `whole_number`; `fields.field(name)` then `.list()`, `.object(|fields| ...)`, `.map(...)` or `.any()` for the rest. See the tests in `src/http/validate.rs`.
- A rule between fields: `fields.issue("name", "message")`.
- Central routes: `central::http` has `uuid(field)`, `account_type(field)`, `uuid_param`, `int_param` and the extractor `AccountKey`.
- `whole_number` is the port of `integerSchema`. It reads a number or a string of digits as an exact `i64`.

## Repositories

Free async functions that take `&Db`, one per statement. They also take a transaction, since `&Tx` turns into `&Db`:

```rust
let tx = db.begin().await?;
repository::insert_account(&tx, ...).await?;
tx.commit().await?;
```

- Portable lower-case SQL with `?`: `sql("select id from news where id = ?").bind(id)`, `.push_some(" and id < ?", cursor)`, `.push_list(ids)`, `insert("news").set("id", id).or_update(&["id"], &["title"])`, `update("news", sql("id = ?").bind(id)).set_some("title", title)`.
- Rows are structs with `#[derive(Deserialize)]`, one field per selected column. A `bigint` is `i64`, a time is `Timestamp`, a column named `is_*` or `has_*` is `bool`, a JSON column is a `String` of JSON text. Bind JSON as `serde_json::Value`.
- `db.execute` answers how many rows were found, not changed, on every provider. After `or_ignore` that number means nothing on MySQL.
- SQLite has one connection. Inside a transaction every call goes to `tx`; a call to `db` waits for the transaction to end and fails after 30 seconds.
- MySQL 8 ignores the references in the schema, so `on delete cascade` does nothing there. Delete the children yourself when the TypeScript relied on it.
- MySQL and MariaDB compare texts without case. Quote nothing and use no reserved word as an alias. Try every statement on all four.

## Decided differences

- Account types are 1 to 50 characters in every family. The TypeScript had 32 in `economy` and `mcagents`; migration 021 widened the columns.
- Economy amounts are exact `i64` values. Accept a number or a string, and answer a string where the TypeScript answered one.
- JSON bodies are at most 8 MB under `/api/mcmultiverse`, `/api/mcrealm`, `/api/mcpass`, `/api/mcbackpack` and `/api/mcagents-chat`, and 1 MB elsewhere. `src/http/pipeline.rs` does this.
- `/api/mcpass`, `/api/mcbackpack` and `/api/mcachievement` are new. Their tables (migrations 018 to 020), scopes and stubs exist.

## Tests

`tests/server/support/server.rs` starts the whole server on a fresh database with a fixed clock (`START`), files in memory and a fake internet:

```rust
let server = TestServer::with(&[("NEWS_AUTHORS", "editor")]).await;
let editor = server.register("editor").await; // id, handle, access_token, refresh_token
let created = server.post("/api/v1/news").by(&editor).json(json!({ ... })).expect(201).await;
server.get("/api/v1/news/x").expect_error(404, "news_not_found").await;
server.put("/api/mcpass/passes/x").with_master_key().json(json!({ ... })).expect(204).await;
server.clock.set(server.state.now().plus_days(1));
```

- Port every case of the TypeScript test file. Put each case that reaches the database into `every_database! { async fn name(server: TestServer) { ... } }`, which runs it on every provider that is there.
- `.bearer(token)`, `.signed_by(&key)`, `.multipart(fields, file)`, `.bytes(type, body)` and `.send()` (status, headers, body) cover the rest. `support::zip` makes archives, also broken ones.
- Requests of the source module go to `server.internet.serve(url, status, body)`. The brain talks to `config.central_openrouter_url`, so its tests start a small axum server on a free port and pass its address as `CENTRAL_OPENROUTER_URL`.

## Before every commit

Follow [Run the Checks](../skills/run-the-checks/SKILL.md) with the three database addresses set. Dependencies follow the rule in [[repository-map]].
