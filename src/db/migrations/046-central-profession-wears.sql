create table "mcidentity_profession_wears" (
  "id" {serial_key},
  "player_uuid" varchar(36) not null,
  "profession_code" varchar(64) not null,
  "worn_at" bigint not null,
  "worn_cause" varchar(16) not null,
  "removed_at" bigint,
  "removed_cause" varchar(16),
  "replaced_by" varchar(64),
  "played_seconds" bigint not null default 0
);

drop table "mcidentity_profession_logs";
