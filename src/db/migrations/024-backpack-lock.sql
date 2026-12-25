alter table "mcbackpack_backpacks" add column "lock_server_id" varchar(36);

alter table "mcbackpack_backpacks" add column "locked_at" {timestamp};
