create table "mcidentity_keys" (
  "key_uuid" varchar(36) primary key,
  "worn_by" varchar(36) unique,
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

create table "mcidentity_options" (
  "name" varchar(64) primary key,
  "is_enabled" {boolean} not null
);
