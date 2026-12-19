use circuit_core::{Element, Result, Stamp, Var};
use std::any::Any;

/// Exposed metal tip. Instance position is the very end of the pin.
pub struct Pin {
    pub ohms: f64,
    pub film: f64,
}
impl Default for Pin {
    fn default() -> Self {
        Self {
            ohms: 0.012,
            film: 0.,
        }
    }
}
impl Element for Pin {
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
