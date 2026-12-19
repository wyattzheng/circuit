use circuit_core::{Element, Result, Stamp, Var};

/// Ideal coil in henries. The first pin is the dotted end.
pub struct Inductor(pub f64);
impl Element for Inductor {
    fn ports(&self) -> usize {
        2
    }
    fn stamp(&self, id: &str, p: &[Var], s: &mut dyn Stamp) -> Result<()> {
        crate::positive(self.0, id)?;
        let i = crate::branch(id, p, s);
        s.e(&i, &i, -self.0);
        Ok(())
    }
}
