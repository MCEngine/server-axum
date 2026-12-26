create table "mcparty_parties" (
  "party_id" varchar(36) not null primary key,
  "name" varchar(32) not null,
  "leader" varchar(36) not null,
  "created_at" {timestamp} not null,
  constraint "uq_mcparty_parties_name" unique ("name")
);
create table "mcparty_members" (
  "player" varchar(36) not null primary key,
  "player_name" varchar(64) not null,
  "party_id" varchar(36) not null,
  "joined_at" {timestamp} not null,
  constraint "fk_mcparty_members_party" foreign key ("party_id") references "mcparty_parties" ("party_id") on delete cascade
);
create table "mcparty_returns" (
  "party_id" varchar(36) not null primary key,
  "heir" varchar(36) not null,
  "created_at" {timestamp} not null
);
create index "ix_mcparty_returns_heir" on "mcparty_returns" ("heir");
