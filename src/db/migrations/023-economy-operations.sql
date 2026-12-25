create table "mceconomy_operations" (
  "operation_id" varchar(36) primary key,
  "created_at" {timestamp} not null
);

create index "ix_mceconomy_operations_created" on "mceconomy_operations" ("created_at");
