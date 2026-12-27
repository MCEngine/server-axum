create table "mcmultiverse_activity_server_type" (
  "server_id" varchar(36) not null,
  "since_at" {bigint} not null,
  "server_type" varchar(64) not null,
  constraint "pk_mcmultiverse_activity_server_type" primary key ("server_id", "since_at")
);
create table "mcrealm_activity_server_type" (
  "server_id" varchar(36) not null,
  "since_at" {bigint} not null,
  "server_type" varchar(64) not null,
  constraint "pk_mcrealm_activity_server_type" primary key ("server_id", "since_at")
);
