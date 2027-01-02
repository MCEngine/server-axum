create table "mcachievement_definitions" (
  "id" varchar(64) not null primary key,
  "definition" {long_text} not null,
  "updated_at" {timestamp} not null
);
-- MCAchievement keeps progress per scope now, and no server holds progress that must stay.
drop table "mcachievement_progress";
create table "mcachievement_progress" (
  "account_type" varchar(50) not null,
  "account_uuid" varchar(36) not null,
  "achievement_id" varchar(64) not null,
  "scope" varchar(36) not null,
  "amount" integer not null,
  "unlocked_at" {timestamp},
  "updated_at" {timestamp} not null,
  constraint "pk_mcachievement_progress" primary key ("account_type", "account_uuid", "achievement_id", "scope"),
  constraint "fk_mcachievement_progress_account" foreign key ("account_type", "account_uuid") references "universe_accounts" ("account_type", "account_uuid") on delete cascade
);
