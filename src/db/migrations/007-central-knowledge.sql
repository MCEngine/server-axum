create table "mcagents_knowledge" (
  "id" {serial_key},
  "title" varchar(255) not null,
  "content" {text} not null,
  "source" varchar(2048),
  "created_at" {timestamp} not null
);

create table "mcagents_knowledge_embeddings" (
  "knowledge_id" integer not null references "mcagents_knowledge" ("id") on delete cascade,
  "model_name" varchar(255) not null,
  "embedding" {text} not null,
  constraint "pk_mcagents_knowledge_embeddings" primary key ("knowledge_id", "model_name")
);
