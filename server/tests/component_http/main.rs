#![expect(dead_code, clippy::expect_used)]

#[path = "../support/mod.rs"]
mod support;

#[path = "../support/components.rs"]
mod fixtures;

mod admin;
mod chain;
mod export;
mod generations;
mod lifecycle;
mod load;
mod rules;
mod store;
mod store_front;
mod store_older;
mod store_switched_off;
mod store_world;
mod world;
