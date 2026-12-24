create table "mcrealm_world_bundles" (
  "world_id" varchar(36) primary key references "universe_worlds" ("id") on delete cascade,
  "storage_key" varchar(64) not null,
  "size_bytes" {bigint} not null,
  "sha256" varchar(64) not null,
  "uploaded_by" varchar(36) not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null
);
