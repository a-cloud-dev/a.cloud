#![expect(dead_code, clippy::expect_used)]

#[path = "../support/components.rs"]
mod fixtures;

mod admin;
#[cfg(test)]
mod broken_upload;
mod chain;
mod export;
mod generations;
mod hook_limits;
mod hooks;
mod lifecycle;
mod live;
mod live_guards;
mod load;
mod pages;
mod platform;
mod plugin_calls;
mod plugin_mail;
mod rules;
mod sdk;
mod served;
mod store;
mod store_drive;
mod store_events;
mod store_file_actions;
mod store_front;
mod store_gallery;
mod store_keys;
mod store_new_folder;
mod store_open;
mod store_peers;
mod store_refusals;
mod store_security;
mod store_servers;
mod store_signing;
mod store_slow;
mod store_switched_off;
mod store_world;
mod surface;
mod tools;
mod tools_reach;
mod upload_memory;
mod work;
mod work_start;
mod world;
