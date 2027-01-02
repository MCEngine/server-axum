create table "mcmembership_titles" (
  "id" varchar(36) not null,
  "name" varchar(50) not null,
  "display_name" varchar(64) not null,
  "texture" {long_text},
  "created_at" {timestamp} not null,
  constraint "pk_mcmembership_titles" primary key ("id"),
  constraint "uq_mcmembership_titles_name" unique ("name")
);
-- A membership names its title by id. The rows of the old free-text type are dropped.
drop table "mcmembership_memberships";
drop table "mcmembership_archived";
create table "mcmembership_memberships" (
  "account_type" varchar(100) not null,
  "account_uuid" varchar(64) not null,
  "title_id" varchar(36) not null,
  "ended_at" {timestamp},
  "updated_at" {timestamp} not null,
  constraint "pk_mcmembership_memberships" primary key ("account_type", "account_uuid", "title_id")
);
create index "ix_mcmembership_title" on "mcmembership_memberships" ("title_id");
create index "ix_mcmembership_ended" on "mcmembership_memberships" ("ended_at");
create table "mcmembership_archived" (
  "id" {serial_key},
  "account_type" varchar(100) not null,
  "account_uuid" varchar(64) not null,
  "title_id" varchar(36) not null,
  "ended_at" {timestamp},
  "archived_at" {timestamp} not null
);
