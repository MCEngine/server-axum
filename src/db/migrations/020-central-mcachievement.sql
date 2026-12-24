create table "mcachievement_progress" (
  "account_type" varchar(50) not null,
  "account_uuid" varchar(36) not null,
  "achievement_id" varchar(128) not null,
  "tier" integer not null,
  "unlocked_at" {timestamp},
  "updated_at" {timestamp} not null,
  constraint "pk_mcachievement_progress" primary key ("account_type", "account_uuid", "achievement_id"),
  constraint "fk_mcachievement_progress_account" foreign key ("account_type", "account_uuid") references "universe_accounts" ("account_type", "account_uuid") on delete cascade
);
