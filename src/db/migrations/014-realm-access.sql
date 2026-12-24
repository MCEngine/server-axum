alter table "mcrealm_realm_property" add column "status" varchar(16) default 'open' not null;

create table "mcrealm_realm_access" (
  "id" varchar(36) primary key,
  "realm_id" varchar(36) not null references "mcrealm_realms" ("id") on delete cascade,
  "rule" varchar(16) not null,
  "membership_type" varchar(50),
  "account_type" varchar(50),
  "account_uuid" varchar(36),
  "created_at" {timestamp} not null
);

create index "ix_mcrealm_realm_access_realm" on "mcrealm_realm_access" ("realm_id");
