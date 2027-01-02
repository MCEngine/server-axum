create table "plugin_statistic" (
  "bucket" varchar(10) not null,
  "plugin" varchar(64) not null,
  "player_id" varchar(36) not null,
  "subject" varchar(64) not null,
  "event_type" varchar(64) not null,
  "times" {bigint} not null,
  "amount_in" double precision not null,
  "amount_out" double precision not null,
  "first_at" {bigint} not null,
  "last_at" {bigint} not null,
  primary key ("bucket", "plugin", "player_id", "subject", "event_type")
);
