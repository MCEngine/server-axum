create table "central_api_keys" (
  "id" varchar(36) primary key,
  "name" varchar(64) not null unique,
  "public_key" {text} not null,
  "scopes" varchar(255) not null,
  "created_at" {timestamp} not null,
  "last_used_at" {timestamp},
  "revoked_at" {timestamp}
);
