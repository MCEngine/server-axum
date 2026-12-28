create table "plugin_log" (
  "id" varchar(36) not null primary key,
  "plugin" varchar(64) not null,
  "plugin_version" varchar(64) not null,
  "is_audit" {boolean} not null,
  "event_type" varchar(64) not null,
  "category" varchar(16) not null,
  "severity" varchar(16) not null,
  "source" varchar(32) not null,
  "occurred_at" {bigint} not null,
  "recorded_at" {bigint} not null,
  "server_id" varchar(36) not null,
  "instance_id" varchar(36) not null,
  "player_id" varchar(36),
  "actor_type" varchar(16) not null,
  "actor_id" varchar(36),
  "actor_name" varchar(64),
  "correlation_id" varchar(36),
  "attributes" {long_text} not null
);
create index "ix_plugin_log_plugin" on "plugin_log" ("plugin", "is_audit", "occurred_at", "id");
create index "ix_plugin_log_time" on "plugin_log" ("is_audit", "occurred_at", "id");
create index "ix_plugin_log_player" on "plugin_log" ("player_id", "occurred_at");
create index "ix_plugin_log_actor" on "plugin_log" ("actor_id", "occurred_at");
create table "plugin_log_server" (
  "server_id" varchar(36) not null primary key,
  "key_id" varchar(64) not null,
  "created_at" {bigint} not null
);
