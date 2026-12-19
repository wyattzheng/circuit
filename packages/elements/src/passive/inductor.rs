use circuit_core::{Element, Result, Stamp, Var};
use std::any::Any;

/// Inductance in henries, dotted end first.
#[derive(Clone, Copy, Debug)]
pub struct Inductor(pub f64);
impl Element for Inductor {
    fn ports(&self) -> usize {
        2
    }
    fn stamp(&self, id: &str, pins: &[Var], s: &mut dyn Stamp) -> Result<()> {
        Winding {
            coil: *self,
            ohms: 0.,
        }
        .stamp(id, pins, s)
    }
    fn features(&self) -> Vec<&dyn Any> {
        vec![self]
    }
}

/// Copper loss and inductance share a single branch current.
#[derive(Clone, Copy, Debug)]
pub struct Winding {
    pub coil: Inductor,
    pub ohms: f64,
}
impl Element for Winding {
    fn ports(&self) -> usize {
        2
    }
    fn stamp(&self, id: &str, pins: &[Var], s: &mut dyn Stamp) -> Result<()> {
        crate::positive(self.coil.0, id)?;
        if !(self.ohms.is_finite() && self.ohms >= 0.) {
            return Err(format!("invalid winding loss {id}"));
        }
        let i = crate::branch(id, pins, s);
        if self.ohms > 0. {
            s.thermal(id, &[(i.clone(), 1.)], self.ohms);
        }
        s.a(&i, &i, self.ohms);
        s.e(&i, &i, self.coil.0);
        Ok(())
    }
    fn features(&self) -> Vec<&dyn Any> {
        vec![&self.coil, self]
    }
}
