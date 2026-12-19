//! Circuit definitions, physical placement and equation contracts. SI units except geometry (mm).
#![forbid(unsafe_code)]
mod circuit;
mod element;
mod equation;
mod geometry;
mod interaction;
mod law;
pub use law::{Block, PortLaw, Trial};

pub use circuit::{Assembly, Circuit, Expanded};
pub use element::{Element, Instance, PortKind};
pub use equation::{Stamp, Var};
pub use geometry::Point;
pub use interaction::{Generated, Interaction, Origin};

pub type Result<T> = std::result::Result<T, String>;
mod display;
pub use display::{ClockedElement, DisplayState, Pixels, Surface};
