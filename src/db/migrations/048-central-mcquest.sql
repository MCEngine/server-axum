create table "mcquest_quests" (
  "quest_id" varchar(64) not null primary key,
  "definition" {long_text} not null
);
create table "mcquest_progress" (
  "player" varchar(36) not null,
  "quest_id" varchar(64) not null,
  "scope" varchar(36) not null,
  "period" varchar(16) not null,
  "status" varchar(16) not null,
  "progress" {bigint} not null,
  "attempts" {bigint} not null,
  "successes" {bigint} not null,
  "deadline" {bigint} not null,
  constraint "pk_mcquest_progress" primary key ("player", "quest_id", "scope")
);
create table "mcquest_places" (
  "quest_id" varchar(64) not null,
  "scope" varchar(36) not null,
  "taken" {bigint} not null,
  constraint "pk_mcquest_places" primary key ("quest_id", "scope")
);
create table "mcquest_winners" (
  "quest_id" varchar(64) not null,
  "scope" varchar(36) not null,
  "player" varchar(36) not null,
  constraint "pk_mcquest_winners" primary key ("quest_id", "scope", "player")
);
