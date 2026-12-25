# Environment Variables

[Back to README](../../README.md)

Every key the server reads. `src/config.rs` checks them once at start. When one is wrong the server stops and
names every wrong key at once.

`.env.example` is a template of this page. The server does not read a `.env` file by itself: Docker's `--env-file`
or your shell has to load it. Never commit `.env`.

## Required

| Key | Type | Notes |
|---|---|---|
| `JWT_SECRET` | text, 32 characters or more | Signs access tokens. It has no default, because a well-known key would let anybody sign in as anybody. A new value ends every access token; refresh tokens stay valid. |

## Runtime

| Key | Type | Default | Notes |
|---|---|---|---|
| `NODE_ENV` | `development`, `test`, `production` | `production` | `production` marks the refresh cookie `Secure`, so browsers send it over HTTPS only. Set `development` for a panel on plain HTTP. The name is kept from the earlier server. |
| `PORT` | 1 to 65535 | `3000` | The server listens on every address of the machine |
| `LOG_LEVEL` | `debug`, `info`, `warn`, `error`, `silent` | `info` | One JSON object for each line |
| `TRUSTED_PROXY_HOPS` | 0 to 10 | `0` | How many proxies in front of the server append to `X-Forwarded-For`. `0` ignores the header. Behind a proxy set it, or every client counts as one address: see [Behind a proxy](deployment.md#behind-a-proxy) |

## Database

| Key | Type | Default | Notes |
|---|---|---|---|
| `DATABASE_PROVIDER` | `sqlite`, `postgresql`, `mysql`, `mariadb` | `sqlite` | Not read from the address, because a MySQL address and a MariaDB address look the same |
| `DATABASE_URL` | text | `file:./dev.sqlite` | SQLite: a path, with or without `file:`. Others: `postgres://user:password@host:5432/dbname` or `mysql://user:password@host:3306/dbname` |

For a database on another machine, say in the address that its certificate is checked: see
[A database on another machine](deployment.md#a-database-on-another-machine).

## Accounts and Sessions

| Key | Type | Default | Notes |
|---|---|---|---|
| `REGISTRATION_ENABLED` | exactly `true` or `false` | `true` | `false` answers `403 registration_closed` to whoever wants an account. Existing accounts still sign in |
| `ACCESS_TOKEN_TTL_SECONDS` | whole number over 0 | `900` | 15 minutes |
| `REFRESH_TOKEN_TTL_SECONDS` | whole number over 0 | `2592000` | 30 days, for the token and the cookie that carries it. A refresh starts the time again |

## Storage

| Key | Type | Default | Notes |
|---|---|---|---|
| `STORAGE_DIR` | path | `./storage` | Uploaded jars, mirrored jars and MCRealm world bundles |

## Central Plugin API

| Key | Type | Default | Notes |
|---|---|---|---|
| `MCCENTRAL_SERVER_API_KEY` | text, 32 characters or more | unset | The master key of the [central plugin routes](../information/central-api.md#keys). It opens everything and never expires. **Leave it unset when every game server has an issued key**: then only those work |
| `MCCENTRAL_RATE_LIMIT_PER_MINUTE` | 1 to 1000000 | `60` | Questions to the central brain and log searches one key may send in a minute. No other request is counted |
| `MCCENTRAL_WORLD_BUNDLE_MAX_MB` | 1 to 65536 | `1024` | The largest MCRealm world bundle |
| `CENTRAL_AGENT_MODEL` | text | `openrouter/free` | The model of the central brain when a question names none |
| `CENTRAL_EMBEDDING_MODEL` | text | `openai/text-embedding-3-small` | Read in lower case. It must be the model MCLog embeds with, or the brain does not find the log |
| `CENTRAL_OPENROUTER_URL` | URL | `https://openrouter.ai/api/v1` | The OpenAI-compatible API the brain calls |
| `CENTRAL_AGENT_MAX_STEPS` | 1 to 20 | `5` | Rounds of one question. The last one always answers |

## News

| Key | Type | Default | Notes |
|---|---|---|---|
| `NEWS_AUTHORS` | account ids, separated by commas | empty | Who may write news. The `id` of an account is in the answer of `GET /api/v1/accounts/{handle}`. It is not the handle, because somebody else can take a handle that was given up. **Empty means nobody**: the server has no staff role, so without a list any stranger who registers could write on the front page |

## Demo Account

| Key | Type | Default | Notes |
|---|---|---|---|
| `DEMO_ACCOUNT_ENABLED` | exactly `true` or `false` | `false` | Creates the account at start and shows its password on `GET /api/v1/meta` |
| `DEMO_ACCOUNT_HANDLE` | 2 to 39 characters | `demo` | |
| `DEMO_ACCOUNT_EMAIL` | email address | `demo@mcengine.local` | |
| `DEMO_ACCOUNT_PASSWORD` | text, 12 characters or more | `demo-password-1234` | |

**The demo account is a real account.** Anybody who reaches the server can sign in with it, create an organization
and publish jars that Minecraft servers then run. Use it for an evaluation only. The server logs a warning at each
start while it is on.

## Reserved

| Key | Type | Default | Notes |
|---|---|---|---|
| `PANEL_ORIGIN` | URL | `http://localhost:5173` | Checked at start and used by nothing. It does not turn on CORS; see [One origin for the panel](deployment.md#one-origin-for-the-panel) |
