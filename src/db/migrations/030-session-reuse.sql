alter table "sessions" add column "previous_refresh_token_hash" char(64);

create index "ix_sessions_previous_refresh_token_hash" on "sessions" ("previous_refresh_token_hash");
