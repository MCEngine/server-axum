---
name: Module Conventions
description: How a feature module of server-axum is written, covering services, routes, validation, repositories and tests.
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
updated: 2026-12-25
---

# Module Conventions

Write a module in the shape of `src/modules/news/`, the complete example: `repository.rs`, `service.rs`, `routes.rs`, `mod.rs`, and its tests in `tests/server/news.rs`. `central/access/` and `central/universe/` have no routes of their own; `mcmultiverse` and `mcrealm` call them.

## Services and routes

- A service is `#[derive(Clone)] pub struct NewsService { app: AppState }` with `impl FromRef<AppState>`. A handler takes it as `State(news): State<NewsService>`. `AppState` holds `config`, `logger`, `clock`, `db`, `storage` and `internet`; `app.now()` is the only clock.
- `mod.rs` exposes `pub fn routes() -> Router<AppState>` with paths relative to the prefix (`/api/v1`, or the prefix of the central family). Path parameters are written `{id}`.
- Handlers return `Result<Response>` or `Result<Json<Value>>` from `crate::error`. Order of extractors: `State`s, the actor, `Params`, `RequestContext`, then `Query` or `JsonBody`. `JsonBody` is always the last one, because it consumes the request.
- Actor extractors in `modules::auth`: `Session(actor)` for a signed-in person (401, or 403 `session_required` for a token), `AnyActor(actor)` for a person or a token, `MaybeActor` for a public route with `.person()`. A route that needs a scope takes `AnyActor` and calls `actor.require_scope(Scope::X)?` as the first line. Central routes need none: the guard in `central/guard.rs` runs before them. One that has to know the caller takes `Extension(caller): Extension<CentralCaller>` and asks `grants(&caller.scopes, CentralScope::X)`.
- Raise only `Error` constructors: `Error::not_found("news_not_found", "No such news item.")`, `.with(json!({...}))` for details. A database error converts with `?` into a bare `internal_error`. No `unwrap`, `expect` or panicking index in a request path.
- Build answers with `json!`; the field order is part of the contract. An `f64` goes through `util::js::json_number`, so `1.0` is written `1`.
- A handler with several writes that belong together runs them in a transaction.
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
- `whole_number` reads a number or a string of digits as an exact `i64`.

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
- A family that keeps items guards each write with a lock the caller names: `universe/sessions.rs` for accounts, `mcbackpack/` for backpacks. Check it in the transaction of the write.
- MySQL 8 ignores the references in the schema, so `on delete cascade` does nothing there. Delete the children in the service.
- MySQL and MariaDB compare texts without case. Quote nothing and use no reserved word as an alias. Try every statement on all four.

## Limits of the central routes

- Account types are 1 to 50 characters in every family, except 100 in `mcmembership`.
- Economy amounts are exact `i64` values. Accept a number or a string; a route that answers a string keeps doing so.
- JSON bodies are at most 64 MB in every family. `src/modules/central/guard.rs` sets this.
- Only the routes in `COSTLY` of the guard are counted for each key. A route that asks an AI or reads a whole table goes into that list; a save never does.

## Tests

`tests/server/support/server.rs` starts the whole server on a fresh database with a fixed clock (`START`), files in memory and a fake internet:

```rust
let editor = server.register("editor").await; // id, handle, access_token, refresh_token
let server = server.restarted(&[("NEWS_AUTHORS", &editor.id)]); // same data, other settings
let created = server.post("/api/v1/news").by(&editor).json(json!({ ... })).expect(201).await;
server.get("/api/v1/news/x").expect_error(404, "news_not_found").await;
server.put("/api/mcpass/passes/x").with_master_key().json(json!({ ... })).expect(204).await;
server.clock.set(server.state.now().plus_days(1));
```

- Put each case that reaches the database into `every_database! { async fn name(server: TestServer) { ... } }`, which runs it on every provider that is there.
- `.bearer(token)`, `.signed_by(&key)`, `.multipart(fields, file)`, `.bytes(type, body)` and `.send()` (status, headers, body) cover the rest. `support::zip` makes archives, also broken ones.
- Requests of the source module go to `server.internet.serve(url, status, body)`. The brain talks to `config.central_openrouter_url`, so its tests start a small axum server on a free port and pass its address as `CENTRAL_OPENROUTER_URL`.

## Before every commit

Follow [Run the Checks](../skills/run-the-checks/SKILL.md) with the three database addresses set. Dependencies follow the rule in [[repository-map]].
