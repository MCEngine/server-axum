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

-- only: mysql mariadb
alter table "news" modify "body" {long_text} not null;

-- only: mysql mariadb
alter table "products" modify "description" {long_text};

-- only: mysql mariadb
alter table "product_versions" modify "changelog" {long_text};

-- only: mysql mariadb
alter table "mcstory_stories" modify "content" {long_text} not null;
