-- only: postgresql
alter table "mceconomy_accounts" alter column "account_type" type varchar(50);

-- only: postgresql
alter table "mceconomy_wallets" alter column "account_type" type varchar(50);

-- only: postgresql
alter table "mceconomy_logs" alter column "account_type" type varchar(50);

-- only: postgresql
alter table "mcagents_accounts" alter column "account_type" type varchar(50);

-- only: postgresql
alter table "mcagents_sessions" alter column "account_type" type varchar(50);

-- only: mysql mariadb
alter table "mceconomy_wallets" drop foreign key "fk_mceconomy_wallets_account";

-- only: mysql mariadb
alter table "mceconomy_accounts" modify "account_type" varchar(50) not null;

-- only: mysql mariadb
alter table "mceconomy_wallets" modify "account_type" varchar(50) not null;

-- only: mysql mariadb
alter table "mceconomy_wallets" add constraint "fk_mceconomy_wallets_account" foreign key ("account_type", "account_uuid") references "mceconomy_accounts" ("account_type", "account_uuid") on delete cascade;

-- only: mysql mariadb
alter table "mceconomy_logs" modify "account_type" varchar(50) not null;

-- only: mysql mariadb
alter table "mcagents_accounts" modify "account_type" varchar(50) not null;

-- only: mysql mariadb
alter table "mcagents_sessions" modify "account_type" varchar(50) not null;

-- only: postgresql
alter table "mcagents_logs" alter column "account_type" type varchar(50);

-- only: mysql mariadb
alter table "mcagents_logs" modify "account_type" varchar(50) not null;

-- only: postgresql
alter table "mcagents_prompts" alter column "account_type" type varchar(50);

-- only: mysql mariadb
alter table "mcagents_prompts" modify "account_type" varchar(50) not null;
