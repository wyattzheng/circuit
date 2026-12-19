use circuit_core::{Element, PortKind, Result, Stamp, Var};
/// Weighted independent drive. A series EMF addresses branch rows.
pub struct Drive {
    pub weights: Vec<f64>,
    pub branch: bool,
    pub bias: f64,
}
impl Element for Drive {
    fn ports(&self) -> usize {
        self.weights.len()
    }
    fn port_kind(&self, _: usize) -> PortKind {
        if self.branch {
            PortKind::Branch
        } else {
            PortKind::Node
        }
    }
    fn stamp(&self, id: &str, p: &[Var], s: &mut dyn Stamp) -> Result<()> {
        for (a, k) in p.iter().zip(&self.weights) {
            if *k != 0. {
                s.drive(a, id, *k, self.bias)
            }
        }
        Ok(())
    }
}
/// An insulated electrode or digital pin. It participates in interaction
/// discovery without adding a spurious nodal equation.
pub struct TerminalGroup(pub usize);
impl Element for TerminalGroup {
    fn ports(&self) -> usize {
        self.0
    }
    fn stamp(&self, _: &str, _: &[Var], _: &mut dyn Stamp) -> Result<()> {
        Ok(())
    }
}
