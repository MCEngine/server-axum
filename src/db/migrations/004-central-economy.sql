create table "mceconomy_accounts" (
  "account_type" varchar(32) not null,
  "account_uuid" varchar(36) not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "pk_mceconomy_accounts" primary key ("account_type", "account_uuid")
);

create table "mceconomy_currencies" (
  "id" {serial_key},
  "system_code" varchar(64) not null unique,
  "display_name" varchar(255) not null,
  "is_transferable" {boolean} not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null
);

create table "mceconomy_wallets" (
  "account_type" varchar(32) not null,
  "account_uuid" varchar(36) not null,
  "currency_id" integer not null references "mceconomy_currencies" ("id"),
  "amount" {bigint} not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "pk_mceconomy_wallets" primary key ("account_type", "account_uuid", "currency_id"),
  constraint "fk_mceconomy_wallets_account" foreign key ("account_type", "account_uuid") references "mceconomy_accounts" ("account_type", "account_uuid") on delete cascade
);

create table "mceconomy_logs" (
  "id" {serial_key},
  "account_type" varchar(32) not null,
  "account_uuid" varchar(36) not null,
  "scope" varchar(32) not null,
  "currency_id" integer not null,
  "amount" {bigint} not null,
  "transaction_uuid" varchar(36),
  "reference_type" varchar(64),
  "reference_id" varchar(255),
  "created_at" {timestamp} not null
);

create index "ix_mceconomy_logs_account" on "mceconomy_logs" ("account_type", "account_uuid");

create table "market_items" (
  "market_name" varchar(255) not null,
  "item_index" integer not null,
  "metadata" {text},
  "buy_price" {bigint} not null,
  "sell_price" {bigint} not null,
  "currency" varchar(64) not null,
  "amount" integer not null,
  constraint "pk_market_items" primary key ("market_name", "item_index")
);

create table "slayerrewards_kills" (
  "id" {serial_key},
  "player_uuid" varchar(36) not null,
  "mob_type" varchar(64) not null,
  "world" varchar(255),
  "x" double precision not null,
  "y" double precision not null,
  "z" double precision not null,
  "created_at" {timestamp} not null
);

create table "slayerrewards_rewards" (
  "id" {serial_key},
  "player_uuid" varchar(36) not null,
  "mob_type" varchar(64) not null,
  "currency" varchar(64) not null,
  "amount" {bigint} not null,
  "created_at" {timestamp} not null
);

create index "ix_slayerrewards_kills_player" on "slayerrewards_kills" ("player_uuid", "id");

create index "ix_slayerrewards_rewards_player" on "slayerrewards_rewards" ("player_uuid", "id");
