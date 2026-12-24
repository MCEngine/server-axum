alter table "universe_world_property" add column "status" varchar(16) default 'open' not null;

create table "universe_world_access" (
  "id" varchar(36) primary key,
  "world_id" varchar(36) not null references "universe_worlds" ("id") on delete cascade,
  "rule" varchar(16) not null,
  "membership_type" varchar(50),
  "account_type" varchar(50),
  "account_uuid" varchar(36),
  "created_at" {timestamp} not null
);

create index "ix_universe_world_access_world" on "universe_world_access" ("world_id");
