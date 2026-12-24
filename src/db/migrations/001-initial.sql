create table "accounts" (
  "id" {id} primary key,
  "type" varchar(8) not null,
  "status" varchar(16) default 'active' not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "accounts_type" check (type in ('user', 'org'))
);

create table "account_profiles" (
  "account_id" {id} primary key references "accounts" ("id") on delete cascade,
  "handle" varchar(39) not null unique,
  "display_name" varchar(64) not null,
  "handle_changed_at" {timestamp},
  "avatar_url" {text},
  "bio" {text},
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "account_profiles_handle_lowercase" check (handle = lower(handle))
);

create table "account_handle_history" (
  "id" {id} primary key,
  "account_id" {id} not null references "accounts" ("id"),
  "handle" varchar(39) not null,
  "released_at" {timestamp} not null
);

create index "ix_handle_history_handle" on "account_handle_history" ("handle");

create table "account_emails" (
  "id" {id} primary key,
  "account_id" {id} not null references "accounts" ("id") on delete cascade,
  "email" varchar(254) not null unique,
  "is_primary" {boolean} default false not null,
  "verified_at" {timestamp},
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null
);

create table "org_members" (
  "org_id" {id} not null references "accounts" ("id") on delete cascade,
  "user_id" {id} not null references "accounts" ("id") on delete cascade,
  "role" varchar(16) not null,
  "invited_by" {id} references "accounts" ("id"),
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "pk_org_members" primary key ("org_id", "user_id"),
  constraint "org_members_role" check (role in ('owner', 'admin', 'maintainer', 'member'))
);

create table "org_settings" (
  "org_id" {id} primary key references "accounts" ("id") on delete cascade,
  "membership_tier" varchar(16) default 'free' not null,
  "storage_quota_bytes" {bigint} not null,
  "storage_used_bytes" {bigint} default 0 not null,
  "max_file_bytes" {bigint} not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "org_settings_used_not_negative" check (storage_used_bytes >= 0)
);

create table "credentials" (
  "account_id" {id} primary key references "accounts" ("id") on delete cascade,
  "password_hash" {text} not null,
  "password_updated_at" {timestamp} not null
);

create table "identities" (
  "id" {id} primary key,
  "account_id" {id} not null references "accounts" ("id") on delete cascade,
  "provider" varchar(16) not null,
  "provider_user_id" varchar(255) not null,
  "created_at" {timestamp} not null,
  constraint "uq_identity_provider_user" unique ("provider", "provider_user_id")
);

create table "sessions" (
  "id" {id} primary key,
  "account_id" {id} not null references "accounts" ("id") on delete cascade,
  "refresh_token_hash" char(64) not null unique,
  "device_label" varchar(64),
  "user_agent" {text},
  "ip_last_seen" varchar(45),
  "created_at" {timestamp} not null,
  "last_used_at" {timestamp} not null,
  "expires_at" {timestamp} not null,
  "revoked_at" {timestamp}
);

create index "ix_sessions_account" on "sessions" ("account_id");

create table "verification_tokens" (
  "id" {id} primary key,
  "account_id" {id} not null references "accounts" ("id") on delete cascade,
  "purpose" varchar(24) not null,
  "email" varchar(254) not null,
  "token_hash" char(64) not null unique,
  "expires_at" {timestamp} not null,
  "consumed_at" {timestamp},
  "created_at" {timestamp} not null,
  constraint "verification_tokens_purpose" check (purpose in ('email_verification', 'password_reset'))
);

create table "api_tokens" (
  "id" {id} primary key,
  "owner_account_id" {id} not null references "accounts" ("id") on delete cascade,
  "name" varchar(64) not null,
  "token_prefix" char(8) not null,
  "token_hash" char(64) not null unique,
  "scopes" {text} not null,
  "expires_at" {timestamp},
  "last_used_at" {timestamp},
  "revoked_at" {timestamp},
  "created_by" {id} not null references "accounts" ("id"),
  "created_at" {timestamp} not null
);

create index "ix_api_tokens_prefix" on "api_tokens" ("token_prefix");

create table "products" (
  "id" {id} primary key,
  "slug" varchar(64) not null unique,
  "owner_org_id" {id} not null references "accounts" ("id"),
  "name" varchar(128) not null,
  "summary" varchar(256) not null,
  "description" {text},
  "kind" varchar(16) not null,
  "repo_url" {text},
  "homepage_url" {text},
  "license" varchar(64),
  "visibility" varchar(16) default 'public' not null,
  "slug_changed_at" {timestamp},
  "downloads_count" {bigint} default 0 not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  "deleted_at" {timestamp},
  constraint "products_slug_lowercase" check (slug = lower(slug)),
  constraint "products_kind" check (kind in ('bukkit_plugin', 'mod_client', 'mod_server')),
  constraint "products_visibility" check (visibility in ('public', 'unlisted', 'private'))
);

create index "ix_products_owner" on "products" ("owner_org_id");

create table "product_slug_history" (
  "id" {id} primary key,
  "product_id" {id} not null references "products" ("id"),
  "slug" varchar(64) not null,
  "released_at" {timestamp} not null
);

create table "product_versions" (
  "id" {id} primary key,
  "product_id" {id} not null references "products" ("id") on delete cascade,
  "version" varchar(64) not null,
  "version_norm" varchar(64) not null,
  "channel" varchar(16) default 'release' not null,
  "changelog" {text},
  "is_latest" {boolean} default false not null,
  "published_at" {timestamp},
  "created_at" {timestamp} not null,
  constraint "uq_product_version" unique ("product_id", "version"),
  constraint "product_versions_channel" check (channel in ('release', 'beta', 'alpha'))
);

create index "ix_product_versions_order" on "product_versions" ("product_id", "version_norm");

create table "product_files" (
  "version_id" {id} primary key references "product_versions" ("id") on delete cascade,
  "file_name" varchar(255) not null,
  "storage_key" varchar(255) not null unique,
  "size_bytes" {bigint} not null,
  "sha256" char(64) not null,
  "content_type" varchar(64) not null,
  "uploaded_by" {id} references "accounts" ("id"),
  "upload_source" varchar(8) not null,
  "created_at" {timestamp} not null,
  constraint "product_files_size_positive" check (size_bytes > 0),
  constraint "product_files_source" check (upload_source in ('web', 'ci')),
  constraint "product_files_name_is_basename" check (file_name not like '%/%' and file_name not like '%\%')
);

create table "product_compatibility" (
  "version_id" {id} not null references "product_versions" ("id") on delete cascade,
  "platform" varchar(16) not null,
  "minecraft_version" varchar(32) not null,
  constraint "pk_product_compatibility" primary key ("version_id", "platform", "minecraft_version")
);

create table "minecraft_servers" (
  "id" {id} primary key,
  "owner_account_id" {id} not null references "accounts" ("id") on delete cascade,
  "server_key" char(26) not null unique,
  "server_url" {text},
  "name" varchar(64) not null,
  "platform" varchar(16),
  "mc_version" varchar(32),
  "agent_version" varchar(32),
  "last_seen_at" {timestamp},
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null
);

create index "ix_servers_owner" on "minecraft_servers" ("owner_account_id");

create table "server_plugins" (
  "server_id" {id} not null references "minecraft_servers" ("id") on delete cascade,
  "plugin_id" varchar(64) not null,
  "product_id" {id} references "products" ("id"),
  "installed_version" varchar(64),
  "installed_sha256" char(64),
  "desired_version" varchar(64),
  "state" varchar(16) default 'installed' not null,
  "last_error" {text},
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "pk_server_plugins" primary key ("server_id", "plugin_id"),
  constraint "server_plugins_state" check (state in ('installed', 'pending_update', 'pending_delete', 'failed'))
);

create table "external_sources" (
  "id" {id} primary key,
  "product_id" {id} references "products" ("id") on delete cascade,
  "server_id" {id} references "minecraft_servers" ("id") on delete cascade,
  "source_type" varchar(24) not null,
  "source_ref" {text} not null,
  "created_at" {timestamp} not null,
  constraint "external_sources_type" check (source_type in ('spigotmc', 'modrinth', 'hangar', 'github_release', 'direct_url'))
);

create table "audit_events" (
  "id" {id} primary key,
  "actor_account_id" {id} references "accounts" ("id"),
  "actor_token_id" {id} references "api_tokens" ("id"),
  "subject_type" varchar(32) not null,
  "subject_id" varchar(64) not null,
  "action" varchar(64) not null,
  "metadata" {json},
  "ip" varchar(45),
  "user_agent" {text},
  "created_at" {timestamp} not null
);

create index "ix_audit_subject" on "audit_events" ("subject_type", "subject_id", "created_at");

create table "fleet_events" (
  "id" {id} primary key,
  "server_id" {id} not null references "minecraft_servers" ("id") on delete cascade,
  "product_id" {id} references "products" ("id"),
  "version_id" {id} references "product_versions" ("id"),
  "action" varchar(16) not null,
  "detail" {json},
  "bytes_sent" {bigint},
  "created_at" {timestamp} not null
);

create index "ix_fleet_events_server_time" on "fleet_events" ("server_id", "created_at");

-- only: sqlite postgresql
create unique index uq_one_primary_email on account_emails (account_id) where is_primary = true;

-- only: sqlite postgresql
create unique index uq_one_owner_per_org on org_members (org_id) where role = 'owner';

-- only: sqlite postgresql
create unique index uq_one_latest_per_channel on product_versions (product_id, channel) where is_latest = true;

-- only: mysql
alter table account_emails
  add column primary_marker char(26)
  generated always as (case when is_primary = 1 then account_id else null end) stored,
  add unique key uq_one_primary_email (primary_marker);

-- only: mysql
alter table org_members
  add column owner_marker char(26)
  generated always as (case when role = 'owner' then org_id else null end) stored,
  add unique key uq_one_owner_per_org (owner_marker);

-- only: mysql
alter table product_versions
  add column latest_marker varchar(80)
  generated always as (case when is_latest = 1 then concat(product_id, ':', channel) else null end) stored,
  add unique key uq_one_latest_per_channel (latest_marker);

-- only: mariadb
-- `rtrim`, because MariaDB refuses a generated column that depends on how `char` is padded.
alter table account_emails
  add column primary_marker char(26)
  generated always as (case when is_primary = 1 then rtrim(account_id) else null end) stored,
  add unique key uq_one_primary_email (primary_marker);

-- only: mariadb
alter table org_members
  add column owner_marker char(26)
  generated always as (case when role = 'owner' then rtrim(org_id) else null end) stored,
  add unique key uq_one_owner_per_org (owner_marker);

-- only: mariadb
alter table product_versions
  add column latest_marker varchar(80)
  generated always as (case when is_latest = 1 then concat(rtrim(product_id), ':', channel) else null end) stored,
  add unique key uq_one_latest_per_channel (latest_marker);
