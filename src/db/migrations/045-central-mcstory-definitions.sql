create table "mcstory_achievement_types" (
  "achievement_key" varchar(64) primary key,
  "title" varchar(200) not null,
  "description" {text} not null
);

insert into mcstory_achievement_types (achievement_key, title, description)
  select achievement_key, min(title), min(description) from mcstory_achievements group by achievement_key;

alter table "mcstory_achievements" drop column "title";

alter table "mcstory_achievements" drop column "description";
