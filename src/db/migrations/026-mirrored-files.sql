alter table "external_sources" add column "account_id" {id} references "accounts" ("id");

alter table "external_sources" add column "storage_key" varchar(64);

alter table "external_sources" add column "file_name" varchar(255);

alter table "external_sources" add column "size_bytes" {bigint};

alter table "external_sources" add column "sha256" varchar(64);

create index "ix_external_sources_created" on "external_sources" ("created_at");
