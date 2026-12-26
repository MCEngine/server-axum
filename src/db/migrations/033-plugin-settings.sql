create table "plugin_settings" (
  "plugin" varchar(64) not null,
  "setting" varchar(190) not null,
  "value" {long_text} not null,
  "updated_at" {timestamp} not null,
  primary key ("plugin", "setting")
);
