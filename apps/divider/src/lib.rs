//! First migration fixture: a physical 50b contact driving a loaded divider.
#![deny(unsafe_code)]
mod bench;
mod kernel;
pub use bench::Settings;
pub use kernel::{Frame, Kernel};
pub mod scene;
#[cfg(target_arch = "wasm32")]
#[allow(unsafe_code)]
mod web;
