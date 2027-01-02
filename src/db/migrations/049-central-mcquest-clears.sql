alter table "mcquest_progress" add column "started_at" {bigint} not null default 0;
create table "mcquest_clears" (
  "player" varchar(36) not null,
  "quest_id" varchar(64) not null,
  "scope" varchar(36) not null,
  "period" varchar(16) not null,
  "started_at" {bigint} not null,
  "ended_at" {bigint} not null,
  "id" varchar(36) not null,
  constraint "pk_mcquest_clears" primary key ("player", "quest_id", "scope", "ended_at", "id")
);
