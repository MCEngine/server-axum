-- When a pass can be played, and what a reward of it costs unless the reward says otherwise.
create table "mcpass_seasons" (
  "pass_id" varchar(255) primary key,
  "starts_at" {bigint},
  "ends_at" {bigint},
  "cost" {text} not null
);

-- What one reward costs. Its item is in "mcpass_items", at the same page and slot.
create table "mcpass_costs" (
  "pass_id" varchar(255) not null,
  "page_index" integer not null,
  "slot" integer not null,
  "cost" {text} not null,
  constraint "pk_mcpass_costs" primary key ("pass_id", "page_index", "slot")
);

-- The rewards an account unlocked, and whether it has the item already.
create table "mcpass_rewards" (
  "account_type" varchar(50) not null,
  "account_uuid" varchar(36) not null,
  "pass_id" varchar(255) not null,
  "page_index" integer not null,
  "slot" integer not null,
  "is_collected" {boolean} default false not null,
  "unlocked_at" {timestamp} not null,
  constraint "pk_mcpass_rewards" primary key ("account_type", "account_uuid", "pass_id", "page_index", "slot")
);

-- What an account did while the pass was active, such as "kill:zombie".
create table "mcpass_progress" (
  "account_type" varchar(50) not null,
  "account_uuid" varchar(36) not null,
  "pass_id" varchar(255) not null,
  "task" varchar(128) not null,
  "amount" {bigint} not null,
  constraint "pk_mcpass_progress" primary key ("account_type", "account_uuid", "pass_id", "task")
);
