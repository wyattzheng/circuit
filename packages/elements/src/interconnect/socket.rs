use circuit_core::{Element, Point, Result, Stamp, Var};
use std::any::Any;

/// Socket position is the hole centre at the surface, axis points inwards.
pub struct Socket {
    pub axis: Point,
    pub radius: f64,
    pub first: f64,
    pub full: f64,
    pub stop: f64,
    pub ohms: f64,
}
impl Default for Socket {
    fn default() -> Self {
        Self {
            axis: Point(0., -1., 0.),
            radius: 0.4,
            first: 1.,
            full: 4.,
            stop: 5.,
            ohms: 0.,
        }
    }
}
impl Element for Socket {
    fn ports(&self) -> usize {
        1
    }
    fn features(&self) -> Vec<&dyn Any> {
        vec![self]
    }
    fn stamp(&self, _: &str, _: &[Var], _: &mut dyn Stamp) -> Result<()> {
        Ok(())
    }
}
