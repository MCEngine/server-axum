-- Sessions are short-lived, so nothing is carried over.
drop table "mcagentschat_sessions";

create table "mcagentschat_sessions" (
  "session_id" varchar(36) primary key,
  "plugin" varchar(64) not null,
  "model_id" varchar(255) not null,
  "turns" {long_text} not null,
  "total_tokens" integer not null,
  "updated_at" {timestamp} not null
);
