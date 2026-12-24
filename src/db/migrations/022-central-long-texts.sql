-- only: mysql mariadb
alter table "market_items" modify "metadata" {long_text};

-- only: mysql mariadb
alter table "mcagents_logs" modify "chat_history" {long_text} not null;

-- only: mysql mariadb
alter table "mcagentschat_sessions" modify "turns" {long_text} not null;

-- only: mysql mariadb
alter table "mclog_logs" modify "contents" {long_text} not null;

-- only: mysql mariadb
alter table "mclog_embeddings" modify "embedding" {long_text} not null;

-- only: mysql mariadb
alter table "mcagents_knowledge" modify "content" {long_text} not null;

-- only: mysql mariadb
alter table "mcagents_knowledge_embeddings" modify "embedding" {long_text} not null;
