create table "mcagents_platforms" (
  "id" {serial_key},
  "display_name" varchar(64) not null unique,
  "url" varchar(2048) not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null
);

create table "mcagents_models" (
  "platform_id" integer not null references "mcagents_platforms" ("id") on delete cascade,
  "model_id" varchar(255) not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "pk_mcagents_models" primary key ("platform_id", "model_id")
);

create table "mcagents_accounts" (
  "account_type" varchar(32) not null,
  "account_uuid" varchar(64) not null,
  "platform_id" integer not null references "mcagents_platforms" ("id") on delete cascade,
  "token" {text} not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "pk_mcagents_accounts" primary key ("account_type", "account_uuid", "platform_id")
);

create table "mcagents_sessions" (
  "account_type" varchar(32) not null,
  "account_uuid" varchar(64) not null,
  "platform_id" integer not null,
  "model_id" varchar(255) not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "pk_mcagents_sessions" primary key ("account_type", "account_uuid")
);

create table "mcagents_logs" (
  "id" {serial_key},
  "account_type" varchar(32) not null,
  "account_uuid" varchar(64) not null,
  "platform_id" integer not null,
  "model_id" varchar(255) not null,
  "chat_history" {text} not null,
  "token_total_usage" integer not null,
  "created_at" {timestamp} not null
);

create index "ix_mcagents_logs_account" on "mcagents_logs" ("account_type", "account_uuid", "id");

create table "mcagents_prompts" (
  "account_type" varchar(32) not null,
  "account_uuid" varchar(64) not null,
  "prompt_id" varchar(128) not null,
  "prompt" {text} not null,
  "tools" {text} not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "pk_mcagents_prompts" primary key ("account_type", "account_uuid", "prompt_id")
);
