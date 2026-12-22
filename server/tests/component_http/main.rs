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
mod world;
