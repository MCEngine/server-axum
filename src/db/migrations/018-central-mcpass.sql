create table "mcpass_definitions" (
  "id" varchar(255) primary key,
  "head_texture" {text} not null,
  "currency" varchar(64) default '' not null,
  "level_cost" {bigint} default 0 not null,
  "max_level" integer default 0 not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null
);

create table "mcpass_items" (
  "pass_id" varchar(255) not null references "mcpass_definitions" ("id") on delete cascade,
  "page_index" integer not null,
  "contents" {long_text} not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "pk_mcpass_items" primary key ("pass_id", "page_index")
);

create table "mcpass_passes" (
  "id" {serial_key},
  "account_type" varchar(50) not null,
  "account_uuid" varchar(36) not null,
  "mcpass_id" varchar(255) not null,
  "is_active" {boolean} default false not null,
  "points" integer default 0 not null,
  "level" integer default 0 not null,
  "ends_at" {timestamp},
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "uq_mcpass_passes_account" unique ("account_type", "account_uuid", "mcpass_id"),
  constraint "fk_mcpass_passes_account" foreign key ("account_type", "account_uuid") references "universe_accounts" ("account_type", "account_uuid") on delete cascade
);
