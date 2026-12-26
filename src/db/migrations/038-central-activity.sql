create table "mcmultiverse_activity_event" (
  "id" varchar(36) not null primary key,
  "event_type" varchar(64) not null,
  "event_version" integer not null,
  "category" varchar(16) not null,
  "severity" varchar(16) not null,
  "source" varchar(32) not null,
  "occurred_at" {bigint} not null,
  "recorded_at" {bigint} not null,
  "network_id" varchar(64) not null,
  "plugin_version" varchar(64) not null,
  "server_id" varchar(36) not null,
  "instance_id" varchar(36) not null,
  "world_id" varchar(36),
  "player_id" varchar(36),
  "session_id" varchar(36),
  "correlation_id" varchar(36),
  "attributes" {long_text} not null,
  "schema_version" integer not null
);
create index "ix_mcmultiverse_activity_event_time" on "mcmultiverse_activity_event" ("occurred_at", "id");
create index "ix_mcmultiverse_activity_event_type" on "mcmultiverse_activity_event" ("event_type", "occurred_at");
create index "ix_mcmultiverse_activity_event_player" on "mcmultiverse_activity_event" ("player_id", "occurred_at");
create table "mcmultiverse_activity_audit" (
  "id" varchar(36) not null primary key,
  "event_type" varchar(64) not null,
  "event_version" integer not null,
  "category" varchar(16) not null,
  "severity" varchar(16) not null,
  "source" varchar(32) not null,
  "occurred_at" {bigint} not null,
  "recorded_at" {bigint} not null,
  "network_id" varchar(64) not null,
  "plugin_version" varchar(64) not null,
  "server_id" varchar(36) not null,
  "instance_id" varchar(36) not null,
  "world_id" varchar(36),
  "player_id" varchar(36),
  "session_id" varchar(36),
  "correlation_id" varchar(36),
  "attributes" {long_text} not null,
  "schema_version" integer not null
);
create index "ix_mcmultiverse_activity_audit_time" on "mcmultiverse_activity_audit" ("occurred_at", "id");
create index "ix_mcmultiverse_activity_audit_type" on "mcmultiverse_activity_audit" ("event_type", "occurred_at");
create index "ix_mcmultiverse_activity_audit_player" on "mcmultiverse_activity_audit" ("player_id", "occurred_at");
create table "mcmultiverse_activity_stay" (
  "id" varchar(36) not null primary key,
  "session_id" varchar(36) not null,
  "player_id" varchar(36) not null,
  "server_id" varchar(36) not null,
  "instance_id" varchar(36) not null,
  "world_id" varchar(36),
  "entered_at" {bigint} not null,
  "seen_at" {bigint} not null,
  "is_open" {boolean} not null,
  "end_reason" varchar(32),
  "is_estimated" {boolean} not null,
  "updated_at" {bigint} not null
);
create index "ix_mcmultiverse_activity_stay_time" on "mcmultiverse_activity_stay" ("entered_at", "id");
create index "ix_mcmultiverse_activity_stay_player" on "mcmultiverse_activity_stay" ("player_id", "seen_at");
create index "ix_mcmultiverse_activity_stay_updated" on "mcmultiverse_activity_stay" ("updated_at");
create index "ix_mcmultiverse_activity_stay_open" on "mcmultiverse_activity_stay" ("is_open", "server_id");
create table "mcmultiverse_activity_first" (
  "scope_kind" varchar(16) not null,
  "scope_id" varchar(36) not null,
  "player_id" varchar(36) not null,
  "first_at" {bigint} not null,
  constraint "pk_mcmultiverse_activity_first" primary key ("scope_kind", "scope_id", "player_id")
);
create index "ix_mcmultiverse_activity_first_time" on "mcmultiverse_activity_first" ("first_at");
create table "mcmultiverse_activity_sample" (
  "id" varchar(36) not null primary key,
  "server_id" varchar(36) not null,
  "instance_id" varchar(36) not null,
  "world_id" varchar(36),
  "taken_at" {bigint} not null,
  "metrics" {long_text} not null
);
create index "ix_mcmultiverse_activity_sample_time" on "mcmultiverse_activity_sample" ("taken_at", "id");
create table "mcmultiverse_activity_period" (
  "kind" varchar(16) not null,
  "zone" varchar(64) not null,
  "scope_kind" varchar(16) not null,
  "scope_id" varchar(36) not null,
  "from_at" {bigint} not null,
  "to_at" {bigint} not null,
  "calculated_at" {bigint} not null,
  "report" {long_text} not null,
  constraint "pk_mcmultiverse_activity_period" primary key ("kind", "zone", "scope_kind", "scope_id", "from_at")
);
create index "ix_mcmultiverse_activity_period_time" on "mcmultiverse_activity_period" ("from_at");
create table "mcmultiverse_activity_state" (
  "name" varchar(32) not null primary key,
  "holder" varchar(36),
  "until_at" {bigint} not null,
  "done_at" {bigint} not null
);
create table "mcmultiverse_activity_server" (
  "server_id" varchar(36) not null primary key,
  "key_id" varchar(64) not null,
  "created_at" {bigint} not null
);
create table "mcrealm_activity_event" (
  "id" varchar(36) not null primary key,
  "event_type" varchar(64) not null,
  "event_version" integer not null,
  "category" varchar(16) not null,
  "severity" varchar(16) not null,
  "source" varchar(32) not null,
  "occurred_at" {bigint} not null,
  "recorded_at" {bigint} not null,
  "network_id" varchar(64) not null,
  "plugin_version" varchar(64) not null,
  "server_id" varchar(36) not null,
  "instance_id" varchar(36) not null,
  "realm_id" varchar(36),
  "universe_id" varchar(36),
  "world_id" varchar(36),
  "player_id" varchar(36),
  "session_id" varchar(36),
  "correlation_id" varchar(36),
  "attributes" {long_text} not null,
  "schema_version" integer not null
);
create index "ix_mcrealm_activity_event_time" on "mcrealm_activity_event" ("occurred_at", "id");
create index "ix_mcrealm_activity_event_type" on "mcrealm_activity_event" ("event_type", "occurred_at");
create index "ix_mcrealm_activity_event_player" on "mcrealm_activity_event" ("player_id", "occurred_at");
create table "mcrealm_activity_audit" (
  "id" varchar(36) not null primary key,
  "event_type" varchar(64) not null,
  "event_version" integer not null,
  "category" varchar(16) not null,
  "severity" varchar(16) not null,
  "source" varchar(32) not null,
  "occurred_at" {bigint} not null,
  "recorded_at" {bigint} not null,
  "network_id" varchar(64) not null,
  "plugin_version" varchar(64) not null,
  "server_id" varchar(36) not null,
  "instance_id" varchar(36) not null,
  "realm_id" varchar(36),
  "universe_id" varchar(36),
  "world_id" varchar(36),
  "player_id" varchar(36),
  "session_id" varchar(36),
  "correlation_id" varchar(36),
  "attributes" {long_text} not null,
  "schema_version" integer not null
);
create index "ix_mcrealm_activity_audit_time" on "mcrealm_activity_audit" ("occurred_at", "id");
create index "ix_mcrealm_activity_audit_type" on "mcrealm_activity_audit" ("event_type", "occurred_at");
create index "ix_mcrealm_activity_audit_player" on "mcrealm_activity_audit" ("player_id", "occurred_at");
create table "mcrealm_activity_stay" (
  "id" varchar(36) not null primary key,
  "session_id" varchar(36) not null,
  "player_id" varchar(36) not null,
  "server_id" varchar(36) not null,
  "instance_id" varchar(36) not null,
  "realm_id" varchar(36),
  "universe_id" varchar(36),
  "world_id" varchar(36),
  "entered_at" {bigint} not null,
  "seen_at" {bigint} not null,
  "is_open" {boolean} not null,
  "end_reason" varchar(32),
  "is_estimated" {boolean} not null,
  "updated_at" {bigint} not null
);
create index "ix_mcrealm_activity_stay_time" on "mcrealm_activity_stay" ("entered_at", "id");
create index "ix_mcrealm_activity_stay_player" on "mcrealm_activity_stay" ("player_id", "seen_at");
create index "ix_mcrealm_activity_stay_updated" on "mcrealm_activity_stay" ("updated_at");
create index "ix_mcrealm_activity_stay_open" on "mcrealm_activity_stay" ("is_open", "server_id");
create table "mcrealm_activity_first" (
  "scope_kind" varchar(16) not null,
  "scope_id" varchar(36) not null,
  "player_id" varchar(36) not null,
  "first_at" {bigint} not null,
  constraint "pk_mcrealm_activity_first" primary key ("scope_kind", "scope_id", "player_id")
);
create index "ix_mcrealm_activity_first_time" on "mcrealm_activity_first" ("first_at");
create table "mcrealm_activity_sample" (
  "id" varchar(36) not null primary key,
  "server_id" varchar(36) not null,
  "instance_id" varchar(36) not null,
  "world_id" varchar(36),
  "taken_at" {bigint} not null,
  "metrics" {long_text} not null
);
create index "ix_mcrealm_activity_sample_time" on "mcrealm_activity_sample" ("taken_at", "id");
create table "mcrealm_activity_period" (
  "kind" varchar(16) not null,
  "zone" varchar(64) not null,
  "scope_kind" varchar(16) not null,
  "scope_id" varchar(36) not null,
  "from_at" {bigint} not null,
  "to_at" {bigint} not null,
  "calculated_at" {bigint} not null,
  "report" {long_text} not null,
  constraint "pk_mcrealm_activity_period" primary key ("kind", "zone", "scope_kind", "scope_id", "from_at")
);
create index "ix_mcrealm_activity_period_time" on "mcrealm_activity_period" ("from_at");
create table "mcrealm_activity_state" (
  "name" varchar(32) not null primary key,
  "holder" varchar(36),
  "until_at" {bigint} not null,
  "done_at" {bigint} not null
);
create table "mcrealm_activity_server" (
  "server_id" varchar(36) not null primary key,
  "key_id" varchar(64) not null,
  "created_at" {bigint} not null
);
