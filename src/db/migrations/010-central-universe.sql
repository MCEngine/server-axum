create table "universe_accounts" (
  "account_type" varchar(50) not null,
  "account_uuid" varchar(36) not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "pk_universe_accounts" primary key ("account_type", "account_uuid")
);

create table "universe_account_property" (
  "account_type" varchar(50) not null,
  "account_uuid" varchar(36) not null,
  "inventory_page_limit" integer default 1 not null,
  "enderchest_page_limit" integer default 1 not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "fk_universe_account_property_account" foreign key ("account_type", "account_uuid") references "universe_accounts" ("account_type", "account_uuid") on delete cascade,
  constraint "pk_universe_account_property" primary key ("account_type", "account_uuid")
);

create table "universe_account_session" (
  "account_type" varchar(50) not null,
  "account_uuid" varchar(36) not null,
  "server_id" varchar(36) not null,
  "locked_at" {timestamp} not null,
  constraint "fk_universe_account_session_account" foreign key ("account_type", "account_uuid") references "universe_accounts" ("account_type", "account_uuid") on delete cascade,
  constraint "pk_universe_account_session" primary key ("account_type", "account_uuid")
);

create table "universe_worlds" (
  "id" varchar(36) primary key,
  "account_type" varchar(50),
  "account_uuid" varchar(36),
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "fk_universe_worlds_owner" foreign key ("account_type", "account_uuid") references "universe_accounts" ("account_type", "account_uuid") on delete restrict
);

create table "universe_world_property" (
  "world_id" varchar(36) primary key references "universe_worlds" ("id") on delete cascade,
  "world_name" varchar(64) not null unique,
  "environment" varchar(50) default 'normal' not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null
);

create table "universe_world_chest" (
  "id" varchar(36) primary key,
  "world_id" varchar(36) not null references "universe_worlds" ("id") on delete cascade,
  "x" integer not null,
  "y" integer not null,
  "z" integer not null,
  "contents" {long_text} not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "uq_universe_world_chest_block" unique ("world_id", "x", "y", "z")
);

create table "mcmultiverse_account_inventory" (
  "account_type" varchar(50) not null,
  "account_uuid" varchar(36) not null,
  "page_number" integer not null,
  "contents" {long_text} not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "fk_mcmultiverse_account_inventory_account" foreign key ("account_type", "account_uuid") references "universe_accounts" ("account_type", "account_uuid") on delete cascade,
  constraint "pk_mcmultiverse_account_inventory" primary key ("account_type", "account_uuid", "page_number")
);

create table "mcmultiverse_account_enderchest" (
  "account_type" varchar(50) not null,
  "account_uuid" varchar(36) not null,
  "page_number" integer not null,
  "contents" {long_text} not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "fk_mcmultiverse_account_enderchest_account" foreign key ("account_type", "account_uuid") references "universe_accounts" ("account_type", "account_uuid") on delete cascade,
  constraint "pk_mcmultiverse_account_enderchest" primary key ("account_type", "account_uuid", "page_number")
);

create table "mcmultiverse_account_equipment" (
  "account_type" varchar(50) not null,
  "account_uuid" varchar(36) not null,
  "contents" {long_text} not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "fk_mcmultiverse_account_equipment_account" foreign key ("account_type", "account_uuid") references "universe_accounts" ("account_type", "account_uuid") on delete cascade,
  constraint "pk_mcmultiverse_account_equipment" primary key ("account_type", "account_uuid")
);

create table "mcrealm_realm_types" (
  "id" {serial_key},
  "system_code" varchar(50) not null unique,
  "display_name" varchar(64) not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null
);

create table "mcrealm_realms" (
  "id" varchar(36) primary key,
  "realm_type_id" integer not null references "mcrealm_realm_types" ("id") on delete restrict,
  "account_type" varchar(50),
  "account_uuid" varchar(36),
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "fk_mcrealm_realms_owner" foreign key ("account_type", "account_uuid") references "universe_accounts" ("account_type", "account_uuid") on delete restrict
);

create table "mcrealm_realm_property" (
  "realm_id" varchar(36) primary key references "mcrealm_realms" ("id") on delete cascade,
  "realm_name" varchar(64) not null unique,
  "display_name" varchar(64) not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null
);

create table "mcrealm_realm_world" (
  "world_id" varchar(36) primary key references "universe_worlds" ("id") on delete cascade,
  "realm_id" varchar(36) not null references "mcrealm_realms" ("id") on delete restrict,
  "created_at" {timestamp} not null
);

create table "mcrealm_account_inventory" (
  "realm_id" varchar(36) not null references "mcrealm_realms" ("id") on delete cascade,
  "account_type" varchar(50) not null,
  "account_uuid" varchar(36) not null,
  "page_number" integer not null,
  "contents" {long_text} not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "fk_mcrealm_account_inventory_account" foreign key ("account_type", "account_uuid") references "universe_accounts" ("account_type", "account_uuid") on delete cascade,
  constraint "pk_mcrealm_account_inventory" primary key ("realm_id", "account_type", "account_uuid", "page_number")
);

create table "mcrealm_account_enderchest" (
  "realm_id" varchar(36) not null references "mcrealm_realms" ("id") on delete cascade,
  "account_type" varchar(50) not null,
  "account_uuid" varchar(36) not null,
  "page_number" integer not null,
  "contents" {long_text} not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "fk_mcrealm_account_enderchest_account" foreign key ("account_type", "account_uuid") references "universe_accounts" ("account_type", "account_uuid") on delete cascade,
  constraint "pk_mcrealm_account_enderchest" primary key ("realm_id", "account_type", "account_uuid", "page_number")
);

create table "mcrealm_account_equipment" (
  "realm_id" varchar(36) not null references "mcrealm_realms" ("id") on delete cascade,
  "account_type" varchar(50) not null,
  "account_uuid" varchar(36) not null,
  "contents" {long_text} not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "fk_mcrealm_account_equipment_account" foreign key ("account_type", "account_uuid") references "universe_accounts" ("account_type", "account_uuid") on delete cascade,
  constraint "pk_mcrealm_account_equipment" primary key ("realm_id", "account_type", "account_uuid")
);
