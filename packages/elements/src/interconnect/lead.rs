use crate::{Inductor, Winding};
use circuit_core::{Element, Result, Stamp, Var};
use std::f64::consts::TAU;
/// Finite wire with a series voltage and a Foster network for skin loss.
pub struct Lead {
    pub coil: Inductor,
    pub ohm: f64,
    pub volt: f64,
    pub losses: Vec<(f64, f64)>,
}
impl Element for Lead {
    fn ports(&self) -> usize {
        2
    }
    fn features(&self) -> Vec<&dyn std::any::Any> {
        vec![&self.coil, self]
    }
    fn stamp(&self, id: &str, p: &[Var], s: &mut dyn Stamp) -> Result<()> {
        if self.coil.0 == 0. && self.ohm > 0. {
            let branch = crate::branch(id, p, s);
            s.a(&branch, &branch, self.ohm);
            s.thermal(id, &[(branch, 1.)], self.ohm);
        } else {
            Winding {
                coil: self.coil,
                ohms: self.ohm,
            }
            .stamp(id, p, s)?;
        }
        let i = Var::Current(id.into());
        s.drive(&i, id, -1., self.volt);
        for (k, &(f, r)) in self.losses.iter().enumerate() {
            let key = format!("{id}/loss{k}");
            let j = Var::Current(key.clone());
            for (a, b) in [(&i, &j), (&j, &i)] {
                s.a(a, a, r);
                s.a(a, b, -r)
            }
            s.e(&j, &j, r / (TAU * f));
            s.thermal(&format!("{id}.loss{k}"), &[(i.clone(), 1.), (j, -1.)], r);
        }
        Ok(())
    }
}
