#![forbid(unsafe_code)]
mod passive;
mod voltage_source;

pub use passive::{Capacitor, Inductor, MutualInductance, Resistor, Winding};
pub use voltage_source::VoltageSource;

use circuit_core::{Result, Stamp, Var};

fn positive(v: f64, id: &str) -> Result<()> {
    if v.is_finite() && v > 0. {
        Ok(())
    } else {
        Err(format!("{id} must have a finite positive value"))
    }
}

/// Add a branch with voltage defined from pin 0 to pin 1.
fn branch(id: &str, p: &[Var], s: &mut dyn Stamp) -> Var {
    let i = Var::Current(id.into());
    for (pin, sign) in p.iter().zip([1., -1.]) {
        s.a(pin, &i, sign);
        s.a(&i, pin, -sign);
    }
    i
}
mod interactions;
mod interconnect;
pub use interactions::Contact;
pub use interconnect::{Pin, Socket};
pub mod instruments;
pub use passive::ParasiticCapacitor;
pub mod radio;
pub use interconnect::Lead;
pub use interconnect::{Drive, TerminalGroup};
