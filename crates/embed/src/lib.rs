mod client;
#[cfg(feature = "onnx")]
pub mod service;

pub use client::{EndpointSource, HttpEmbedder};

pub const DIMENSIONS: usize = acloud_search::DIMENSIONS;
