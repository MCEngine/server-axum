create table "mcbackpack_backpacks" (
  "id" varchar(36) primary key,
  "texture" {text} not null,
  "password_hash" {text},
  "size" integer not null,
  "contents" {long_text},
  "account_type" varchar(50),
  "account_uuid" varchar(36),
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "fk_mcbackpack_backpacks_owner" foreign key ("account_type", "account_uuid") references "universe_accounts" ("account_type", "account_uuid") on delete restrict
);

create index "ix_mcbackpack_backpacks_owner" on "mcbackpack_backpacks" ("account_type", "account_uuid", "created_at");
