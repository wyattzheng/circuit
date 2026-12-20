//! The application owns wiring, measurement sessions and published snapshots.
#![deny(unsafe_code)]
// Reuse the transient supply driver from examples in the bench tests.
#[cfg(test)]
extern crate self as am_bench;
mod audio;
mod board;
pub mod capture;
pub mod detector;
mod fields;
pub mod fixture;
pub mod framing;
pub mod hardware;
mod instruments;
pub mod oscillation;
pub use instruments::scope;
pub mod receiver;
mod signals;
pub mod supply;
pub mod tuning;
#[cfg(target_arch = "wasm32")]
#[allow(unsafe_code)]
mod web;
