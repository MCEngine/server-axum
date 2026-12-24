import type { ColumnType, Generated, Insertable, Selectable, Updateable } from 'kysely';

/**
 * The typed shape of every table, matching `wiki/information/data-model.md`.
 *
 * Timestamps are declared as `string` on the way out and `string` on the way in:
 * the driver returns a `Date` on PostgreSQL and MySQL and a string on SQLite, so
 * `src/db/plugins.ts` normalizes reads to ISO-8601 UTC and every caller sees one
 * type. Doing it there rather than at each call site is what keeps a repository
 * free of dialect knowledge.
 */
type Timestamp = ColumnType<string, string, string>;

/** Stored as `1`/`0` on SQLite and MySQL; normalized on read. */
type Bool = ColumnType<boolean, boolean, boolean>;

export type AccountType = 'user' | 'org';
export type AccountStatus = 'active' | 'suspended' | 'deleted';
export type OrgRole = 'owner' | 'admin' | 'maintainer' | 'member';
export type MembershipTier = 'free' | 'pro' | 'enterprise';
export type IdentityProvider = 'github' | 'google' | 'discord';
export type ProductKind = 'bukkit_plugin' | 'mod_client' | 'mod_server';
export type ProductVisibility = 'public' | 'unlisted' | 'private';
export type ReleaseChannel = 'release' | 'beta' | 'alpha';
export type UploadSource = 'web' | 'ci';
export type ServerPlatform = 'spigot' | 'paper' | 'folia';
export type ServerPluginState = 'installed' | 'pending_update' | 'pending_delete' | 'failed';
export type SourceType = 'spigotmc' | 'modrinth' | 'hangar' | 'github_release' | 'direct_url';
export type FleetAction =
  | 'version_check'
  | 'download'
  | 'install'
  | 'update'
  | 'delete'
  | 'failed';

export interface AccountsTable {
  id: string;
  type: AccountType;
  status: AccountStatus;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface AccountProfilesTable {
  account_id: string;
  handle: string;
  display_name: string;
  handle_changed_at: Timestamp | null;
  avatar_url: string | null;
  bio: string | null;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface AccountHandleHistoryTable {
  id: string;
  account_id: string;
  handle: string;
  released_at: Timestamp;
}

export interface AccountEmailsTable {
  id: string;
  account_id: string;
  email: string;
  is_primary: Bool;
  verified_at: Timestamp | null;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface OrgMembersTable {
  org_id: string;
  user_id: string;
  role: OrgRole;
  invited_by: string | null;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface OrgSettingsTable {
  org_id: string;
  membership_tier: MembershipTier;
  storage_quota_bytes: number;
  storage_used_bytes: number;
  max_file_bytes: number;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface CredentialsTable {
  account_id: string;
  password_hash: string;
  password_updated_at: Timestamp;
}

export interface IdentitiesTable {
  id: string;
  account_id: string;
  provider: IdentityProvider;
  provider_user_id: string;
  created_at: Timestamp;
}

export interface SessionsTable {
  id: string;
  account_id: string;
  refresh_token_hash: string;
  device_label: string | null;
  user_agent: string | null;
  ip_last_seen: string | null;
  created_at: Timestamp;
  last_used_at: Timestamp;
  expires_at: Timestamp;
  revoked_at: Timestamp | null;
}

export interface VerificationTokensTable {
  id: string;
  account_id: string;
  purpose: 'email_verification' | 'password_reset';
  email: string;
  token_hash: string;
  expires_at: Timestamp;
  consumed_at: Timestamp | null;
  created_at: Timestamp;
}

export interface ApiTokensTable {
  id: string;
  owner_account_id: string;
  name: string;
  token_prefix: string;
  token_hash: string;
  scopes: string;
  expires_at: Timestamp | null;
  last_used_at: Timestamp | null;
  revoked_at: Timestamp | null;
  created_by: string;
  created_at: Timestamp;
}

export interface ProductsTable {
  id: string;
  slug: string;
  owner_org_id: string;
  name: string;
  summary: string;
  description: string | null;
  kind: ProductKind;
  repo_url: string | null;
  homepage_url: string | null;
  license: string | null;
  visibility: ProductVisibility;
  slug_changed_at: Timestamp | null;
  downloads_count: Generated<number>;
  created_at: Timestamp;
  updated_at: Timestamp;
  deleted_at: Timestamp | null;
}

export interface ProductSlugHistoryTable {
  id: string;
  product_id: string;
  slug: string;
  released_at: Timestamp;
}

export interface ProductVersionsTable {
  id: string;
  product_id: string;
  version: string;
  version_norm: string;
  channel: ReleaseChannel;
  changelog: string | null;
  is_latest: Bool;
  published_at: Timestamp | null;
  created_at: Timestamp;
}

export interface ProductFilesTable {
  version_id: string;
  file_name: string;
  storage_key: string;
  size_bytes: number;
  sha256: string;
  content_type: string;
  uploaded_by: string | null;
  upload_source: UploadSource;
  created_at: Timestamp;
}

export interface ProductCompatibilityTable {
  version_id: string;
  platform: string;
  minecraft_version: string;
}

export interface MinecraftServersTable {
  id: string;
  owner_account_id: string;
  server_key: string;
  server_url: string | null;
  name: string;
  platform: ServerPlatform | null;
  mc_version: string | null;
  agent_version: string | null;
  last_seen_at: Timestamp | null;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface ServerPluginsTable {
  server_id: string;
  plugin_id: string;
  product_id: string | null;
  installed_version: string | null;
  installed_sha256: string | null;
  desired_version: string | null;
  state: ServerPluginState;
  last_error: string | null;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface ExternalSourcesTable {
  id: string;
  product_id: string | null;
  server_id: string | null;
  source_type: SourceType;
  source_ref: string;
  created_at: Timestamp;
}

export interface AuditEventsTable {
  id: string;
  actor_account_id: string | null;
  actor_token_id: string | null;
  subject_type: string;
  subject_id: string;
  action: string;
  metadata: string | null;
  ip: string | null;
  user_agent: string | null;
  created_at: Timestamp;
}

export interface FleetEventsTable {
  id: string;
  server_id: string;
  product_id: string | null;
  version_id: string | null;
  action: FleetAction;
  detail: string | null;
  bytes_sent: number | null;
  created_at: Timestamp;
}

export interface NewsTable {
  id: string;
  author_account_id: string;
  title: string;
  summary: string;
  /** Markdown, as it was written. Never HTML. */
  body: string;
  /** When it was pulled from view, or null while it is visible. */
  hidden_at: Timestamp | null;
  created_at: Timestamp;
  updated_at: Timestamp;
}

/*
 * The central plugin tables. Every column is named as the plugin's own SQL
 * backend names it, so the schema reads the same on both sides of the wire.
 */

/** An auto-numbered key: generated on insert, a number on read. */
type Serial = ColumnType<number, number | undefined, never>;

export interface McidentityProfessionsTable {
  system_code: string;
  display_name: string;
  created_at: Timestamp;
}

export interface McidentityPlayerStatsTable {
  player_uuid: string;
  stat_points: number;
  energy: number;
  health: number;
  food: number;
  strength: number;
  defense: number;
  wisdom: number;
  luck: number;
  agility: number;
  resilience: number;
  updated_at: Timestamp;
}

export interface McidentityPlayerProfessionsTable {
  player_uuid: string;
  profession_code: string;
  equipped_at: Timestamp;
}

export interface McidentityPlayerProfessionProgressTable {
  player_uuid: string;
  profession_code: string;
  level: number;
  exp: number;
  updated_at: Timestamp;
}

export interface McidentityProfessionLogsTable {
  id: Serial;
  player_uuid: string;
  profession_code: string;
  action_type: string;
  created_at: Timestamp;
}

/** `mcidentity_skills` and `mcidentity_runes`. */
export interface McidentityCatalogueTable {
  system_code: string;
  display_name: string;
  item: string | null;
  created_at: Timestamp;
}

/**
 * `mcidentity_equipped_skills` and `mcidentity_equipped_runes`. `item_code` is a
 * code for a rune and a whole serialized item for a skill.
 */
export interface McidentityEquippedTable {
  player_uuid: string;
  slot: number;
  item_code: string;
  updated_at: Timestamp;
}

export interface McidentityCosmeticsTable {
  player_uuid: string;
  skin: string | null;
  aura: string | null;
  updated_at: Timestamp;
}

export interface MceconomyAccountsTable {
  account_type: string;
  account_uuid: string;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface MceconomyCurrenciesTable {
  id: Serial;
  system_code: string;
  display_name: string;
  is_transferable: Bool;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface MceconomyWalletsTable {
  account_type: string;
  account_uuid: string;
  currency_id: number;
  amount: number;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface MceconomyLogsTable {
  id: Serial;
  account_type: string;
  account_uuid: string;
  scope: string;
  currency_id: number;
  amount: number;
  transaction_uuid: string | null;
  reference_type: string | null;
  reference_id: string | null;
  created_at: Timestamp;
}

export interface MarketItemsTable {
  market_name: string;
  item_index: number;
  metadata: string | null;
  buy_price: number;
  sell_price: number;
  currency: string;
  amount: number;
}

export interface SlayerrewardsKillsTable {
  id: Serial;
  player_uuid: string;
  mob_type: string;
  world: string | null;
  x: number;
  y: number;
  z: number;
  created_at: Timestamp;
}

export interface SlayerrewardsRewardsTable {
  id: Serial;
  player_uuid: string;
  mob_type: string;
  currency: string;
  amount: number;
  created_at: Timestamp;
}

export interface McagentsPlatformsTable {
  id: Serial;
  display_name: string;
  url: string;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface McagentsModelsTable {
  platform_id: number;
  model_id: string;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface McagentsAccountsTable {
  account_type: string;
  account_uuid: string;
  platform_id: number;
  token: string;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface McagentsSessionsTable {
  account_type: string;
  account_uuid: string;
  platform_id: number;
  model_id: string;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface McagentsLogsTable {
  id: Serial;
  account_type: string;
  account_uuid: string;
  platform_id: number;
  model_id: string;
  chat_history: string;
  token_total_usage: number;
  created_at: Timestamp;
}

export interface McagentsPromptsTable {
  account_type: string;
  account_uuid: string;
  prompt_id: string;
  prompt: string;
  tools: string;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface McmembershipMembershipsTable {
  account_type: string;
  account_uuid: string;
  type: string;
  ended_at: string | null;
  updated_at: Timestamp;
}

export interface McmembershipArchivedTable {
  id: Serial;
  account_type: string;
  account_uuid: string;
  type: string;
  ended_at: string | null;
  archived_at: Timestamp;
}

export interface McagentschatSessionsTable {
  session_id: string;
  mode: string;
  model_id: string;
  turns: string;
  total_tokens: number;
  updated_at: Timestamp;
}

export interface McpackagePackagesTable {
  server_id: string;
  platform: string;
  project_id: string;
  version_id: string;
  version: string;
  file_name: string;
  installed_time: string;
  updated_at: Timestamp;
}

export interface MclogLogsTable {
  id: Serial;
  contents: string;
  created_at: Timestamp;
}

export interface MclogEmbeddingsTable {
  log_id: number;
  model_name: string;
  /** A JSON array of numbers. */
  embedding: string;
}

export interface McagentsKnowledgeTable {
  id: Serial;
  title: string;
  content: string;
  source: string | null;
  created_at: Timestamp;
}

export interface McagentsKnowledgeEmbeddingsTable {
  knowledge_id: number;
  model_name: string;
  /** A JSON array of numbers. */
  embedding: string;
}

export interface McstoryStoriesTable {
  id: string;
  title: string;
  content: string;
  /** Both null for a story about the world rather than one account. */
  account_type: string | null;
  account_uuid: string | null;
  source: string;
  created_at: Timestamp;
}

export interface McstoryAchievementsTable {
  account_type: string;
  account_uuid: string;
  achievement_key: string;
  title: string;
  description: string;
  source: string;
  awarded_at: Timestamp;
}

/** An account as MCMultiverse and MCRealm key it: a type and a UUID. */
interface UniverseAccountKey {
  account_type: string;
  account_uuid: string;
}

export interface UniverseAccountsTable extends UniverseAccountKey {
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface UniverseAccountPropertyTable extends UniverseAccountKey {
  inventory_page_limit: number;
  enderchest_page_limit: number;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface UniverseAccountSessionTable extends UniverseAccountKey {
  server_id: string;
  locked_at: Timestamp;
}

export interface UniverseWorldsTable {
  id: string;
  account_type: string | null;
  account_uuid: string | null;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface UniverseWorldPropertyTable {
  world_id: string;
  world_name: string;
  environment: string;
  /** `open` or `closed`; a closed world refuses access and keeps its data. */
  status: ColumnType<string, string | undefined, string>;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface UniverseWorldChestTable {
  id: string;
  world_id: string;
  x: number;
  y: number;
  z: number;
  contents: string;
  created_at: Timestamp;
  updated_at: Timestamp;
}

/** One page of an inventory or an ender chest. */
export interface UniversePageTable extends UniverseAccountKey {
  page_number: number;
  contents: string;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface UniverseEquipmentTable extends UniverseAccountKey {
  contents: string;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface McrealmRealmTypesTable {
  id: Serial;
  system_code: string;
  display_name: string;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface McrealmRealmsTable {
  id: string;
  realm_type_id: number;
  account_type: string | null;
  account_uuid: string | null;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface McrealmRealmPropertyTable {
  realm_id: string;
  realm_name: string;
  display_name: string;
  /** `open` or `closed`; a closed realm refuses access and keeps its data. */
  status: ColumnType<string, string | undefined, string>;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface McrealmRealmWorldTable {
  world_id: string;
  realm_id: string;
  created_at: Timestamp;
}

export interface McrealmPageTable extends UniversePageTable {
  realm_id: string;
}

export interface McrealmEquipmentTable extends UniverseEquipmentTable {
  realm_id: string;
}

/**
 * One access rule: `require` names a membership type, `allow` and `deny` name
 * an account. The subject column is the world or the realm the rule guards.
 */
export interface AccessRuleColumns {
  id: string;
  rule: string;
  membership_type: string | null;
  account_type: string | null;
  account_uuid: string | null;
  created_at: Timestamp;
}

export interface UniverseWorldAccessTable extends AccessRuleColumns {
  world_id: string;
}

export interface McrealmRealmAccessTable extends AccessRuleColumns {
  realm_id: string;
}

/** An account's membership type; past `expires_at` it counts as none. */
export interface UniverseAccountMembershipTable extends UniverseAccountKey {
  membership_type: string;
  expires_at: Timestamp | null;
  created_at: Timestamp;
  updated_at: Timestamp;
}

/** A scoped ML-DSA-65 key for the central plugin routes; only the public key is kept. */
export interface CentralApiKeysTable {
  id: string;
  name: string;
  /** Base64 of the raw 1952 byte ML-DSA-65 public key. */
  public_key: string;
  scopes: string;
  created_at: Timestamp;
  last_used_at: Timestamp | null;
  revoked_at: Timestamp | null;
}

/** One MCRealm game server instance and the address players are transferred to. */
export interface McrealmInstancesTable {
  server_id: string;
  name: string;
  host: string;
  port: number;
  max_worlds: number;
  heartbeat_at: Timestamp;
  created_at: Timestamp;
  updated_at: Timestamp;
}

/** Which instance has a world loaded, until `expires_at` unless renewed. */
export interface McrealmWorldLeasesTable {
  world_id: string;
  server_id: string;
  acquired_at: Timestamp;
  expires_at: Timestamp;
}

/** A single use transfer ticket, kept by its SHA-256. */
export interface McrealmTransferTicketsTable {
  ticket_hash: string;
  account_type: string;
  account_uuid: string;
  world_id: string;
  target_server_id: string;
  expires_at: Timestamp;
  created_at: Timestamp;
}

/** The current zipped folder of an MCRealm world, stored under `storage_key`. */
export interface McrealmWorldBundlesTable {
  world_id: string;
  storage_key: string;
  size_bytes: ColumnType<number, number, number>;
  sha256: string;
  uploaded_by: string;
  created_at: Timestamp;
  updated_at: Timestamp;
}

export interface Database {
  accounts: AccountsTable;
  account_profiles: AccountProfilesTable;
  account_handle_history: AccountHandleHistoryTable;
  account_emails: AccountEmailsTable;
  org_members: OrgMembersTable;
  org_settings: OrgSettingsTable;
  credentials: CredentialsTable;
  identities: IdentitiesTable;
  sessions: SessionsTable;
  verification_tokens: VerificationTokensTable;
  api_tokens: ApiTokensTable;
  products: ProductsTable;
  product_slug_history: ProductSlugHistoryTable;
  product_versions: ProductVersionsTable;
  product_files: ProductFilesTable;
  product_compatibility: ProductCompatibilityTable;
  minecraft_servers: MinecraftServersTable;
  server_plugins: ServerPluginsTable;
  external_sources: ExternalSourcesTable;
  audit_events: AuditEventsTable;
  fleet_events: FleetEventsTable;
  news: NewsTable;
  mcidentity_professions: McidentityProfessionsTable;
  mcidentity_player_stats: McidentityPlayerStatsTable;
  mcidentity_player_professions: McidentityPlayerProfessionsTable;
  mcidentity_player_profession_progress: McidentityPlayerProfessionProgressTable;
  mcidentity_profession_logs: McidentityProfessionLogsTable;
  mcidentity_skills: McidentityCatalogueTable;
  mcidentity_runes: McidentityCatalogueTable;
  mcidentity_equipped_skills: McidentityEquippedTable;
  mcidentity_equipped_runes: McidentityEquippedTable;
  mcidentity_cosmetics: McidentityCosmeticsTable;
  mceconomy_accounts: MceconomyAccountsTable;
  mceconomy_currencies: MceconomyCurrenciesTable;
  mceconomy_wallets: MceconomyWalletsTable;
  mceconomy_logs: MceconomyLogsTable;
  market_items: MarketItemsTable;
  slayerrewards_kills: SlayerrewardsKillsTable;
  slayerrewards_rewards: SlayerrewardsRewardsTable;
  mcagents_platforms: McagentsPlatformsTable;
  mcagents_models: McagentsModelsTable;
  mcagents_accounts: McagentsAccountsTable;
  mcagents_sessions: McagentsSessionsTable;
  mcagents_logs: McagentsLogsTable;
  mcagents_prompts: McagentsPromptsTable;
  mcmembership_memberships: McmembershipMembershipsTable;
  mcmembership_archived: McmembershipArchivedTable;
  mcagentschat_sessions: McagentschatSessionsTable;
  mcpackage_packages: McpackagePackagesTable;
  mclog_logs: MclogLogsTable;
  mclog_embeddings: MclogEmbeddingsTable;
  mcagents_knowledge: McagentsKnowledgeTable;
  mcagents_knowledge_embeddings: McagentsKnowledgeEmbeddingsTable;
  mcstory_stories: McstoryStoriesTable;
  mcstory_achievements: McstoryAchievementsTable;
  universe_accounts: UniverseAccountsTable;
  universe_account_property: UniverseAccountPropertyTable;
  universe_account_session: UniverseAccountSessionTable;
  universe_worlds: UniverseWorldsTable;
  universe_world_property: UniverseWorldPropertyTable;
  universe_world_chest: UniverseWorldChestTable;
  mcmultiverse_account_inventory: UniversePageTable;
  mcmultiverse_account_equipment: UniverseEquipmentTable;
  mcmultiverse_account_enderchest: UniversePageTable;
  mcrealm_realm_types: McrealmRealmTypesTable;
  mcrealm_realms: McrealmRealmsTable;
  mcrealm_realm_property: McrealmRealmPropertyTable;
  mcrealm_realm_world: McrealmRealmWorldTable;
  mcrealm_account_inventory: McrealmPageTable;
  mcrealm_account_equipment: McrealmEquipmentTable;
  mcrealm_account_enderchest: McrealmPageTable;
  central_api_keys: CentralApiKeysTable;
  universe_world_access: UniverseWorldAccessTable;
  universe_account_membership: UniverseAccountMembershipTable;
  mcrealm_realm_access: McrealmRealmAccessTable;
  mcrealm_instances: McrealmInstancesTable;
  mcrealm_world_leases: McrealmWorldLeasesTable;
  mcrealm_transfer_tickets: McrealmTransferTicketsTable;
  mcrealm_world_bundles: McrealmWorldBundlesTable;
}

export type Account = Selectable<AccountsTable>;
export type NewAccount = Insertable<AccountsTable>;
export type AccountUpdate = Updateable<AccountsTable>;
export type Product = Selectable<ProductsTable>;
export type NewProduct = Insertable<ProductsTable>;
export type ProductVersion = Selectable<ProductVersionsTable>;
export type ProductFile = Selectable<ProductFilesTable>;
export type ApiToken = Selectable<ApiTokensTable>;
export type ServerPlugin = Selectable<ServerPluginsTable>;
export type MinecraftServer = Selectable<MinecraftServersTable>;
