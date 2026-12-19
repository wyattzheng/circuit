//! Local constitutive laws. All quantities use SI units.
use std::rc::Rc;

/// A trial step relative to the accepted DC point. The history is immutable
/// until Newton converges. `scale` converts a charge to its companion current.
pub struct Trial<'a> {
    pub bias: &'a [f64],
    pub current: &'a [f64],
    pub delta: &'a [f64],
    pub scale: f64,
    pub history: f64,
    pub drive: f64,
}

/// Local output layout is currents followed by the row-major Jacobian.
/// Each model owns its physical constants, state equation and step limiter.
pub trait PortLaw {
    fn width(&self) -> usize;
    fn dc(&self, v: &[f64], out: &mut [f64]);
    /// Write changes in current and the total derivative. Return scaled charge.
    fn incremental(&self, trial: Trial<'_>, out: &mut [f64]) -> f64;
    fn damping(&self, _delta: &[f64], _bdf: bool) -> f64 {
        1.
    }
    fn seed(&self, _delta: &mut [f64]) {}
}

#[derive(Clone)]
pub struct Block {
    pub start: usize,
    pub model: Rc<dyn PortLaw>,
}
