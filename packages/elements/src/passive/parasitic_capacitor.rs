use crate::Capacitor;
use circuit_core::{Element, Result, Stamp, Var};
use std::any::Any;

/// A normal capacitance with a declared physical source.
pub struct ParasiticCapacitor {
    pub capacitor: Capacitor,
    pub origin: &'static str,
}
impl Element for ParasiticCapacitor {
    fn ports(&self) -> usize {
        self.capacitor.ports()
    }
    fn features(&self) -> Vec<&dyn Any> {
        vec![self, &self.capacitor]
    }
    fn stamp(&self, id: &str, pins: &[Var], s: &mut dyn Stamp) -> Result<()> {
        self.capacitor.stamp(id, pins, s)
    }
}
