create table "universe_account_names" (
  "account_type" varchar(50) not null,
  "account_uuid" varchar(36) not null,
  "name" varchar(32) not null,
  "created_at" {timestamp} not null,
  constraint "pk_universe_account_names" primary key ("account_type", "account_uuid"),
  constraint "uq_universe_account_names_name" unique ("account_type", "name"),
  constraint "fk_universe_account_names_account" foreign key ("account_type", "account_uuid") references "universe_accounts" ("account_type", "account_uuid") on delete cascade
);
