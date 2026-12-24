-- only: sqlite postgresql
drop index "ix_mcstory_stories_player";

-- only: mysql mariadb
drop index "ix_mcstory_stories_player" on "mcstory_stories";

alter table "mcstory_stories" rename column "player_uuid" to "account_uuid";

alter table "mcstory_stories" add column "account_type" varchar(50);

update mcstory_stories set account_type = 'player' where account_uuid is not null;

create index "ix_mcstory_stories_account" on "mcstory_stories" ("account_type", "account_uuid", "created_at");

alter table "mcstory_achievements" rename to "mcstory_achievements_v1";

create table "mcstory_achievements" (
  "account_type" varchar(50) not null,
  "account_uuid" varchar(36) not null,
  "achievement_key" varchar(64) not null,
  "title" varchar(200) not null,
  "description" {text} not null,
  "source" varchar(100) not null,
  "awarded_at" {timestamp} not null,
  constraint "pk_mcstory_achievements_account" primary key ("account_type", "account_uuid", "achievement_key")
);

insert into mcstory_achievements
  (account_type, account_uuid, achievement_key, title, description, source, awarded_at)
  select 'player', player_uuid, achievement_key, title, description, source, awarded_at
  from mcstory_achievements_v1;

drop table "mcstory_achievements_v1";
