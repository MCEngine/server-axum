create table "news" (
  "id" {id} primary key,
  "author_account_id" {id} not null references "accounts" ("id"),
  "title" varchar(200) not null,
  "summary" varchar(300) not null,
  "body" {text} not null,
  "hidden_at" {timestamp},
  "created_at" {timestamp} not null,
  "updated_at" {timestamp} not null
);

create index "ix_news_hidden_at" on "news" ("hidden_at", "id");
