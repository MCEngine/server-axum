//! Tests of the server as a whole, one file per module.

// Not every module uses every helper.
#[allow(dead_code)]
mod support;

mod central_item_parcels;
mod central_keys;
mod constraints;
mod database;
mod demo_account;
mod http;
mod news;
mod repository;

mod audit;
mod auth;
mod fleet;
mod identity;
mod product;
mod source;

mod central_access;
mod central_activity;
mod central_brain;
mod central_chat;
mod central_economy;
mod central_identity;
mod central_mcachievement;
mod central_mcagents;
mod central_mcbackpack;
mod central_mclog;
mod central_mcmultiverse;
mod central_mcparty;
mod central_mcpass;
mod central_mcquest;
mod central_mcrealm;
mod central_mcstory;
mod central_membership;
mod central_packages;
mod central_plugin_log;
mod central_settings;
