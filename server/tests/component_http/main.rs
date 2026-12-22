#![cfg(feature = "component-runtime")]
#![expect(dead_code, clippy::expect_used)]

#[path = "../support/mod.rs"]
mod support;

#[path = "../support/components.rs"]
mod fixtures;

mod chain;
mod generations;
mod lifecycle;
mod load;
mod platform;
mod rules;
mod sdk;
mod work;
mod world;
