use circuit_core::{Element, Result, Stamp, Var};

/// Capacitance in farads.
pub struct Capacitor(pub f64);
impl Element for Capacitor {
    fn features(&self) -> Vec<&dyn std::any::Any> {
        vec![self]
    }
    fn ports(&self) -> usize {
        2
    }
    fn stamp(&self, id: &str, p: &[Var], s: &mut dyn Stamp) -> Result<()> {
        crate::positive(self.0, id)?;
        let value = self.0;
        for (a, b) in [(&p[0], &p[1]), (&p[1], &p[0])] {
            s.e(a, a, value);
            s.e(a, b, -value);
        }
        Ok(())
    }
}
