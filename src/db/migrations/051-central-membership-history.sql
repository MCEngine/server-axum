-- One row for each time an account got a title. It replaces the archive, which kept only the end.
drop table "mcmembership_archived";
create table "mcmembership_history" (
  "id" {serial_key},
  "account_type" varchar(100) not null,
  "account_uuid" varchar(64) not null,
  "title_id" varchar(36) not null,
  "title_name" varchar(50) not null,
  "received_at" {timestamp} not null,
  "ends_at" {timestamp},
  "ended_at" {timestamp},
  "end_reason" varchar(16),
  "given_by" varchar(64)
);
create index "ix_mcmembership_history_account" on "mcmembership_history" ("account_uuid", "title_id");
create index "ix_mcmembership_history_title" on "mcmembership_history" ("title_id");
