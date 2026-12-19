use circuit_core::{Element, Result, Stamp, Var};

/// Ideal independent source in volts. Positive pin first.
pub struct VoltageSource(pub f64);
impl Element for VoltageSource {
    fn ports(&self) -> usize {
        2
    }
    fn stamp(&self, id: &str, p: &[Var], s: &mut dyn Stamp) -> Result<()> {
        let i = super::branch(id, p, s);
        s.drive(&i, id, -1., self.0);
        Ok(())
    }
}
