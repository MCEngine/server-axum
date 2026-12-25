alter table "mcidentity_equipped_skills" add column "skill_code" varchar(255);

create unique index "uq_mcidentity_equipped_skills_code" on "mcidentity_equipped_skills" ("player_uuid", "skill_code");
