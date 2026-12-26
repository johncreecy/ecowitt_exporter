//! Collects soil moisture readings from an Ecowitt gateway and renders them for
//! Prometheus. The binary in `main.rs` serves the result over HTTP.

pub mod collector;
pub mod exporter;
