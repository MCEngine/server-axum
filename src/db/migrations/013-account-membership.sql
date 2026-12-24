create table "universe_account_membership" (
  "account_type" varchar(50) not null,
  "account_uuid" varchar(36) not null,
  "membership_type" varchar(50) not null,
  "expires_at" {timestamp},
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "pk_universe_account_membership" primary key ("account_type", "account_uuid"),
  constraint "fk_universe_account_membership_account" foreign key ("account_type", "account_uuid") references "universe_accounts" ("account_type", "account_uuid") on delete cascade
);
