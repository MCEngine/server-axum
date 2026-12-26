create table "mcmultiverse_item_parcels" (
  "id" varchar(36) not null primary key,
  "account_type" varchar(50),
  "account_uuid" varchar(36),
  "world_id" varchar(36),
  "x" integer,
  "y" integer,
  "z" integer,
  "contents" {long_text} not null,
  "claimed_by" varchar(36),
  "claimed_at" {timestamp},
  "finished_at" {timestamp},
  "created_at" {timestamp} not null
);
create index "ix_mcmultiverse_item_parcels_account" on "mcmultiverse_item_parcels" ("account_type", "account_uuid");
create index "ix_mcmultiverse_item_parcels_world" on "mcmultiverse_item_parcels" ("world_id", "finished_at");
create index "ix_mcmultiverse_item_parcels_finished" on "mcmultiverse_item_parcels" ("finished_at");
create table "mcrealm_item_parcels" (
  "id" varchar(36) not null primary key,
  "realm_id" varchar(36),
  "account_type" varchar(50),
  "account_uuid" varchar(36),
  "world_id" varchar(36),
  "x" integer,
  "y" integer,
  "z" integer,
  "contents" {long_text} not null,
  "claimed_by" varchar(36),
  "claimed_at" {timestamp},
  "finished_at" {timestamp},
  "created_at" {timestamp} not null
);
create index "ix_mcrealm_item_parcels_account" on "mcrealm_item_parcels" ("account_type", "account_uuid");
create index "ix_mcrealm_item_parcels_world" on "mcrealm_item_parcels" ("world_id", "finished_at");
create index "ix_mcrealm_item_parcels_finished" on "mcrealm_item_parcels" ("finished_at");
