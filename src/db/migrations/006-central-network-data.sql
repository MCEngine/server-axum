create table "mcmembership_memberships" (
  "account_type" varchar(100) not null,
  "account_uuid" varchar(64) not null,
  "type" varchar(150) not null,
  "ended_at" {timestamp},
  "updated_at" {timestamp} not null,
  constraint "pk_mcmembership_memberships" primary key ("account_type", "account_uuid", "type")
);

create table "mcmembership_archived" (
  "id" {serial_key},
  "account_type" varchar(100) not null,
  "account_uuid" varchar(64) not null,
  "type" varchar(150) not null,
  "ended_at" {timestamp},
  "archived_at" {timestamp} not null
);

create table "mcagentschat_sessions" (
  "session_id" varchar(36) primary key,
  "mode" varchar(8) not null,
  "model_id" varchar(255) not null,
  "turns" {text} not null,
  "total_tokens" integer not null,
  "updated_at" {timestamp} not null
);

create table "mcpackage_packages" (
  "server_id" varchar(36) not null,
  "platform" varchar(32) not null,
  "project_id" varchar(255) not null,
  "version_id" varchar(255) not null,
  "version" varchar(255) not null,
  "file_name" varchar(255) not null,
  "installed_time" varchar(64) not null,
  "updated_at" {timestamp} not null,
  constraint "pk_mcpackage_packages" primary key ("server_id", "platform", "project_id")
);

create table "mclog_logs" (
  "id" {serial_key},
  "contents" {text} not null,
  "created_at" {timestamp} not null
);

create table "mclog_embeddings" (
  "log_id" integer not null references "mclog_logs" ("id") on delete cascade,
  "model_name" varchar(255) not null,
  "embedding" {text} not null,
  constraint "pk_mclog_embeddings" primary key ("log_id", "model_name")
);

create index "ix_mclog_embeddings_model" on "mclog_embeddings" ("model_name");
