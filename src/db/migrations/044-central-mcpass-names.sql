-- The name players see. A pass is still referred to by its id, and a blank name reads as the id.
alter table "mcpass_definitions" add column "name" varchar(64) default '' not null;
