create table "mcrealm_universes" (
  "id" varchar(36) primary key,
  "realm_id" varchar(36) not null references "mcrealm_realms" ("id") on delete restrict,
  "universe_name" varchar(64) not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "uq_mcrealm_universes_name" unique ("realm_id", "universe_name")
);

-- A realm and its first universe may share an id, because they are in two tables.
insert into "mcrealm_universes" ("id", "realm_id", "universe_name", "created_at", "updated_at")
  select "id", "id", 'main', "created_at", "updated_at" from "mcrealm_realms";

create table "mcrealm_universe_worlds" (
  "world_id" varchar(36) primary key references "universe_worlds" ("id") on delete cascade,
  "universe_id" varchar(36) not null references "mcrealm_universes" ("id") on delete restrict,
  "world_name" varchar(64) not null,
  "created_at" {timestamp} not null,
  constraint "uq_mcrealm_universe_worlds_name" unique ("universe_id", "world_name")
);

insert into "mcrealm_universe_worlds" ("world_id", "universe_id", "world_name", "created_at")
  select w."world_id", w."realm_id", p."world_name", w."created_at" from "mcrealm_realm_world" w
  join "universe_world_property" p on p."world_id" = w."world_id";

drop table "mcrealm_realm_world";

-- only: postgresql
alter table "universe_world_property" alter column "world_name" type varchar(255);

-- only: mysql mariadb
alter table "universe_world_property" modify "world_name" varchar(255) not null;

-- only: sqlite postgresql
create unique index "uq_universe_world_property_name_case" on "universe_world_property" (lower("world_name"));

-- only: sqlite postgresql
create unique index "uq_mcrealm_realm_property_name_case" on "mcrealm_realm_property" (lower("realm_name"));

-- only: sqlite postgresql
create unique index "uq_mcrealm_universes_name_case" on "mcrealm_universes" ("realm_id", lower("universe_name"));

-- only: sqlite postgresql
create unique index "uq_mcrealm_universe_worlds_name_case" on "mcrealm_universe_worlds" ("universe_id", lower("world_name"));
