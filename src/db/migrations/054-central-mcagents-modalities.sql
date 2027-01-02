-- What an account chose for each kind of AI work. Without a model the default counts, and so without a switch.
create table "mcagents_modalities" (
  "account_type" varchar(50) not null,
  "account_uuid" varchar(64) not null,
  "modality" varchar(32) not null,
  "platform_id" integer,
  "model_id" varchar(255),
  "is_on" {boolean},
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null,
  constraint "pk_mcagents_modalities" primary key ("account_type", "account_uuid", "modality")
);

-- The one model of an account moved into the table above, and conversations belong to the plugin that had them.
drop table "mcagents_sessions";
drop table "mcagents_logs";
