import { z } from 'zod';

/**
 * Every environment variable this service reads, validated once at startup.
 *
 * Parsing here rather than reaching for `process.env` at the call site means a
 * missing or malformed value fails the process immediately, with the name of
 * the key, instead of surfacing as `undefined` somewhere far away at the first
 * request that happens to need it.
 */
const schema = z.object({
  NODE_ENV: z.enum(['development', 'test', 'production']).default('development'),
  PORT: z.coerce.number().int().min(1).max(65535).default(3000),

  /**
   * Which SQL engine the persistence layer targets. Kept separate from the URL
   * because the URL alone does not distinguish MySQL from MariaDB, and the two
   * differ in ways the schema has to know about.
   */
  DATABASE_PROVIDER: z
    .enum(['sqlite', 'postgresql', 'mysql', 'mariadb'])
    .default('sqlite'),
  DATABASE_URL: z.string().min(1).default('file:./dev.sqlite'),

  /** Signing key for access tokens. Refresh tokens are random, not signed. */
  JWT_SECRET: z.string().min(32),
  ACCESS_TOKEN_TTL_SECONDS: z.coerce.number().int().positive().default(900),
  REFRESH_TOKEN_TTL_SECONDS: z.coerce
    .number()
    .int()
    .positive()
    .default(60 * 60 * 24 * 30),

  /** Where artifact bytes are written when storage is backed by the disk. */
  STORAGE_DIR: z.string().min(1).default('./storage'),

  /**
   * Public origin of the web panel.
   *
   * **Validated here and read nowhere.** It is reserved for an OAuth redirect
   * this service does not yet issue, and it does not configure CORS -- there is
   * no CORS layer to configure, and the refresh cookie is `SameSite=Lax`, so a
   * panel on another origin fails at the preflight and then has no cookie to
   * refresh with. The panel's container image proxies `/api` to this service
   * for exactly that reason. Wiring this up is a change here, not a setting.
   */
  PANEL_ORIGIN: z.string().url().default('http://localhost:5173'),

  LOG_LEVEL: z.enum(['debug', 'info', 'warn', 'error', 'silent']).default('info'),

  /**
   * Handles allowed to write news, comma-separated.
   *
   * **Empty by default, which means nobody.** This service has no staff role,
   * so without a list every signed-in account could publish on the front page —
   * and the first stranger to register would be one of them. Reading news needs
   * no credential; writing it needs a handle named here.
   */
  NEWS_AUTHORS: z
    .string()
    .default('')
    .transform((value) =>
      value
        .split(',')
        .map((handle) => handle.trim().toLowerCase())
        .filter((handle) => handle.length > 0),
    ),

  /**
   * Seeds a demo account and advertises its credentials on `GET /meta`.
   *
   * **Off unless deliberately turned on.** The demo account is a real user
   * account: whoever can reach the panel can sign in as it, create an
   * organization, and publish artifacts that Minecraft servers download and
   * execute. It exists so an evaluation needs no registration, and it is not
   * safe on a deployment you would mind a stranger publishing into.
   *
   * `z.coerce.boolean()` is wrong here -- it makes the string "false" true.
   */
  DEMO_ACCOUNT_ENABLED: z
    .enum(['true', 'false'])
    .default('false')
    .transform((value) => value === 'true'),
  DEMO_ACCOUNT_HANDLE: z.string().min(2).max(39).default('demo'),
  DEMO_ACCOUNT_EMAIL: z.string().email().default('demo@mcengine.local'),
  DEMO_ACCOUNT_PASSWORD: z.string().min(12).default('demo-password-1234'),

  /**
   * The master key of the central plugin routes, which every plugin's
   * `central_server.token` (or `central.MCCENTRAL_SERVER_API_KEY`) may carry.
   * Game servers on the same machine read the same variable name, so one value
   * set once serves both sides. Scoped keys are issued with `npm run central-key`.
   *
   * **Unset by default, which turns the central plugin routes off.** They hold
   * a whole network's player data -- economies, identities, inventories -- so a
   * deployment that has not chosen a secret serves none of it rather than all of
   * it. An empty value counts as unset, because that is what a plugin's
   * `token: ""` placeholder sends. Sixteen characters at least: it is the only
   * credential on those routes.
   */
  MCCENTRAL_SERVER_API_KEY: z
    .string()
    .optional()
    .transform((value) => (value === undefined || value.trim() === '' ? undefined : value.trim()))
    .pipe(z.string().min(16).optional()),

  /**
   * Requests one central caller (the master key or one issued key) may send
   * per minute, across every plugin family. A quit save is one request, so the
   * default leaves a busy network plenty of room while stopping a flood.
   */
  MCCENTRAL_RATE_LIMIT_PER_MINUTE: z.coerce.number().int().min(1).max(1_000_000).default(1200),

  /**
   * The largest zipped world folder MCRealm may upload, in megabytes. Bundles
   * stream to the storage driver, so this caps disk use, not memory.
   */
  MCCENTRAL_WORLD_BUNDLE_MAX_MB: z.coerce.number().int().min(1).max(65_536).default(1024),

  /**
   * The central brain behind MCAgents' `ask_global`. It spends the key the
   * caller sends with each question and keeps none, so these are only which
   * model thinks, which model embeds a search, where the OpenAI-compatible API
   * is, and how many tool rounds one question may take.
   */
  CENTRAL_AGENT_MODEL: z.string().min(1).default('openrouter/free'),
  CENTRAL_EMBEDDING_MODEL: z
    .string()
    .min(1)
    .default('openai/text-embedding-3-small')
    .transform((value) => value.toLowerCase()),
  CENTRAL_OPENROUTER_URL: z.string().url().default('https://openrouter.ai/api/v1'),
  CENTRAL_AGENT_MAX_STEPS: z.coerce.number().int().min(1).max(20).default(5),
});

export type Config = Readonly<z.infer<typeof schema>>;

/**
 * Validates `source` and returns the typed configuration.
 *
 * Takes the environment as an argument rather than reading the global so a test
 * can build a config without mutating `process.env`, which is shared state that
 * leaks between test files.
 */
export function loadConfig(source: NodeJS.ProcessEnv = process.env): Config {
  const result = schema.safeParse(source);

  if (!result.success) {
    const problems = result.error.issues
      .map((issue) => `  ${issue.path.join('.') || '(root)'}: ${issue.message}`)
      .join('\n');
    throw new Error(`Invalid environment configuration:\n${problems}`);
  }

  return Object.freeze(result.data);
}
