create table "mcagents_limits" (
  "account_type" varchar(50) not null,
  "account_uuid" varchar(64) not null,
  "limit_name" varchar(16) not null,
  "amount" {bigint} not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "pk_mcagents_limits" primary key ("account_type", "account_uuid", "limit_name")
);
