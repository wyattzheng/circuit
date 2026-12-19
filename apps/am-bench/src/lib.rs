//! AM application boundary. The existing RF worker supplies the digital buses
//! while panel state and its current return are migrated to native Rust.
#![deny(unsafe_code)]
pub mod framing;
pub mod hardware;
#[cfg(target_arch = "wasm32")]
#[allow(unsafe_code)]
mod web;
