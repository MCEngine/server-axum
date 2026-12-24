create table "mcrealm_instances" (
  "server_id" varchar(36) primary key,
  "name" varchar(64) not null,
  "host" varchar(255) not null,
  "port" integer not null,
  "max_worlds" integer not null,
  "heartbeat_at" {timestamp} not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null
);

create table "mcrealm_world_leases" (
  "world_id" varchar(36) primary key references "universe_worlds" ("id") on delete cascade,
  "server_id" varchar(36) not null references "mcrealm_instances" ("server_id") on delete cascade,
  "acquired_at" {timestamp} not null,
  "expires_at" {timestamp} not null
);

create table "mcrealm_transfer_tickets" (
  "ticket_hash" varchar(64) primary key,
  "account_type" varchar(50) not null,
  "account_uuid" varchar(36) not null,
  "world_id" varchar(36) not null references "universe_worlds" ("id") on delete cascade,
  "target_server_id" varchar(36) not null references "mcrealm_instances" ("server_id") on delete cascade,
  "expires_at" {timestamp} not null,
  "created_at" {timestamp} not null
);
