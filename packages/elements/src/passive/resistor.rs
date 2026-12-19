use circuit_core::{Element, Result, Stamp, Var};

/// Resistance in ohms.
pub struct Resistor(pub f64);
impl Element for Resistor {
    fn ports(&self) -> usize {
        2
    }
    fn stamp(&self, id: &str, p: &[Var], s: &mut dyn Stamp) -> Result<()> {
        crate::positive(self.0, id)?;
        let value = 1. / self.0;
        s.thermal(id, &[(p[0].clone(), 1.), (p[1].clone(), -1.)], value);
        for (a, b) in [(&p[0], &p[1]), (&p[1], &p[0])] {
            s.a(a, a, value);
            s.a(a, b, -value);
        }
        Ok(())
    }
}
