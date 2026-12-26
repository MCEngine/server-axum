create table "mcagents_modes" (
  "account_type" varchar(50) not null,
  "account_uuid" varchar(64) not null,
  "agent_mode" varchar(16) not null,
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "pk_mcagents_modes" primary key ("account_type", "account_uuid")
);
