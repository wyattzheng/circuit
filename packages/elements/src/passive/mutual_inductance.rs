use crate::Inductor;
use circuit_core::{Element, Expanded, Instance, PortKind, Result, Stamp, Var};

/// Signed mutual inductance, in henries. Both pins bind to branch currents.
#[derive(Clone, Copy, Debug)]
pub struct MutualInductance(pub f64);

impl Element for MutualInductance {
    fn features(&self) -> Vec<&dyn std::any::Any> {
        vec![self]
    }
    fn ports(&self) -> usize {
        2
    }
    fn port_kind(&self, _: usize) -> PortKind {
        PortKind::Branch
    }
    fn validate(&self, here: &Instance, circuit: &Expanded) -> Result<()> {
        let inductance = |var: &Var| -> Result<f64> {
            let Var::Current(name) = var else {
                return Err("expected a branch".into());
            };
            let l = circuit
                .get(name)
                .and_then(|part| part.feature::<Inductor>());
            l.map(|v| v.0)
                .ok_or_else(|| format!("missing winding {name}"))
        };
        let a = &here.pins[0];
        let b = &here.pins[1];
        let limit = (inductance(a)? * inductance(b)?).sqrt();
        if a == b || !self.0.is_finite() || self.0.abs() >= limit {
            return Err(format!("invalid winding pair {}", here.id));
        }
        Ok(())
    }
    fn stamp(&self, _: &str, p: &[Var], s: &mut dyn Stamp) -> Result<()> {
        // Our current rows are V - R i - L di/dt = 0.
        s.e(&p[0], &p[1], -self.0);
        s.e(&p[1], &p[0], -self.0);
        Ok(())
    }
}
