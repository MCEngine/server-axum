create table "mcstory_stories" (
  "id" varchar(36) primary key,
  "title" varchar(200) not null,
  "content" {text} not null,
  "player_uuid" varchar(36),
  "source" varchar(100) not null,
  "created_at" {timestamp} not null
);

create index "ix_mcstory_stories_created" on "mcstory_stories" ("created_at");

create index "ix_mcstory_stories_player" on "mcstory_stories" ("player_uuid", "created_at");

create table "mcstory_achievements" (
  "player_uuid" varchar(36) not null,
  "achievement_key" varchar(64) not null,
  "title" varchar(200) not null,
  "description" {text} not null,
  "source" varchar(100) not null,
  "awarded_at" {timestamp} not null,
  constraint "pk_mcstory_achievements" primary key ("player_uuid", "achievement_key")
);
