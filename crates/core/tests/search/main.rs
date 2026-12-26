#![expect(dead_code, clippy::expect_used, clippy::unwrap_used)]

#[path = "../it/common.rs"]
mod common;
#[path = "../it/statements.rs"]
mod statements;

mod agents;
mod crowding;
mod embeddings;
mod freshness;
mod kit;
mod language;
mod latency;
mod operators;
mod outbox;
mod paths;
mod permissions;
mod ranking;
mod rerank;
mod revocation;
mod sources;
mod targets;
mod vectors;
