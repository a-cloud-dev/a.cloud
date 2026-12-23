#![expect(dead_code, clippy::expect_used)]

#[path = "../support/components.rs"]
mod fixtures;

mod admin;
mod chain;
mod export;
mod generations;
mod lifecycle;
mod live;
mod live_guards;
mod load;
pub(crate) mod pages;
mod platform;
mod plugin_calls;
mod plugin_mail;
mod rules;
mod sdk;
mod store;
mod store_drive;
mod store_events;
mod store_file_actions;
mod store_front;
mod store_gallery;
mod store_keys;
mod store_open;
mod store_refusals;
mod store_security;
mod store_switched_off;
mod store_world;
mod surface;
mod tools;
mod tools_reach;
mod work;
mod work_start;
pub(crate) mod world;
