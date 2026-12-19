//! Serial modified nodal analysis. The application supplies one root circuit.
#![forbid(unsafe_code)]
mod ac;
mod assemble;
mod linear;
mod transient;

pub use ac::Response;
use assemble::System;
use circuit_core::{Circuit, Expanded, Result, Var};
use linear::Factor;
pub use transient::Window;

pub struct Solver {
    circuit: Expanded,
    system: System,
    state: Vec<f64>,
    rhs: Vec<f64>,
    steps: u64,
    dt: Option<f64>,
}

fn finite(values: &[f64]) -> Result<()> {
    if values.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err("non-finite numerical result".into())
    }
}

impl Solver {
    /// Expand once and initialize the accepted state at the DC operating point.
    pub fn compile(root: &Circuit) -> Result<Self> {
        let circuit = root.expand()?;
        let system = System::assemble(&circuit)?;
        let rhs = system.bias.clone();
        let mut state = rhs.clone();
        Factor::new(system.a.clone(), state.len())?.apply(&mut state);
        finite(&state)?;
        Ok(Self {
            circuit,
            system,
            state,
            rhs,
            steps: 0,
            dt: None,
        })
    }
    pub fn circuit(&self) -> &Expanded {
        &self.circuit
    }
    pub fn time(&self) -> f64 {
        self.steps as f64 * self.dt.unwrap_or(0.)
    }
    pub fn value(&self, key: &Var) -> Result<f64> {
        self.system.read(&self.state, key)
    }
    pub fn voltage(&self, positive: &str, negative: &str) -> Result<f64> {
        Ok(self.value(&Var::voltage(positive))? - self.value(&Var::voltage(negative))?)
    }
}
