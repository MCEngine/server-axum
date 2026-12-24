alter table "mcidentity_equipped_skills" rename to "mcidentity_equipped_skills_old";

create table "mcidentity_equipped_skills" (
  "player_uuid" varchar(36) not null,
  "slot" integer not null,
  "item_code" {long_text} not null,
  "updated_at" {timestamp} not null,
  constraint "pk_mcidentity_equipped_skill_items" primary key ("player_uuid", "slot")
);

insert into "mcidentity_equipped_skills" (player_uuid, slot, item_code, updated_at)
  select player_uuid, slot, item_code, updated_at from "mcidentity_equipped_skills_old";

drop table "mcidentity_equipped_skills_old";
