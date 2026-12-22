#[cfg(not(feature = "consumer"))]
mod provider;

#[cfg(feature = "consumer")]
mod consumer;
