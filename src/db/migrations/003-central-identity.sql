create table "mcidentity_professions" (
  "system_code" varchar(64) primary key,
  "display_name" varchar(255) not null,
  "created_at" {timestamp} not null
);

create table "mcidentity_player_stats" (
  "player_uuid" varchar(36) primary key,
  "stat_points" integer not null,
  "energy" integer not null,
  "health" integer not null,
  "food" integer not null,
  "strength" integer not null,
  "defense" integer not null,
  "wisdom" integer not null,
  "luck" integer not null,
  "agility" integer not null,
  "resilience" integer not null,
  "updated_at" {timestamp} not null
);

create table "mcidentity_player_professions" (
  "player_uuid" varchar(36) primary key,
  "profession_code" varchar(64) not null references "mcidentity_professions" ("system_code"),
  "equipped_at" {timestamp} not null
);

create table "mcidentity_player_profession_progress" (
  "player_uuid" varchar(36) not null,
  "profession_code" varchar(64) not null,
  "level" integer not null,
  "exp" integer not null,
  "updated_at" {timestamp} not null,
  constraint "pk_mcidentity_player_profession_progress" primary key ("player_uuid", "profession_code")
);

create table "mcidentity_profession_logs" (
  "id" {serial_key},
  "player_uuid" varchar(36) not null,
  "profession_code" varchar(64) not null,
  "action_type" varchar(50) not null,
  "created_at" {timestamp} not null
);

create table "mcidentity_skills" (
  "system_code" varchar(64) primary key,
  "display_name" varchar(255) not null,
  "item" {text},
  "created_at" {timestamp} not null
);

create table "mcidentity_equipped_skills" (
  "player_uuid" varchar(36) not null,
  "slot" integer not null,
  "item_code" varchar(255) not null,
  "updated_at" {timestamp} not null,
  constraint "pk_mcidentity_equipped_skills" primary key ("player_uuid", "slot")
);

create table "mcidentity_runes" (
  "system_code" varchar(64) primary key,
  "display_name" varchar(255) not null,
  "item" {text},
  "created_at" {timestamp} not null
);

create table "mcidentity_equipped_runes" (
  "player_uuid" varchar(36) not null,
  "slot" integer not null,
  "item_code" varchar(255) not null,
  "updated_at" {timestamp} not null,
  constraint "pk_mcidentity_equipped_runes" primary key ("player_uuid", "slot")
);

create table "mcidentity_cosmetics" (
  "player_uuid" varchar(36) primary key,
  "skin" {text},
  "aura" {text},
  "updated_at" {timestamp} not null
);
