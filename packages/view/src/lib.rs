//! Renderer-independent geometry, orthographic camera and pointer projection.
#![forbid(unsafe_code)]
mod camera;
mod mesh;
pub use camera::Camera;
pub use mesh::Mesh;
mod framing;
pub use framing::{Bounds, Framing};
