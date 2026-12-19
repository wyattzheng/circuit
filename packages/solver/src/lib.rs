//! Serial modified nodal analysis. The application supplies one root circuit.
#![forbid(unsafe_code)]
mod ac;
mod assemble;
mod linear;
mod transient;

pub use ac::Response;
pub use assemble::{OperatingPoint, System};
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
        if system.ports.state.is_empty() {
            Factor::new(system.a.clone(), state.len())?.apply(&mut state);
        } else {
            state.clone_from(&system.ports.state);
        }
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
    pub fn equations(&self) -> &System {
        &self.system
    }
    pub fn state(&self) -> &[f64] {
        &self.state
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
fn ensure(ok: bool, message: &str) -> Result<()> {
    if ok { Ok(()) } else { Err(message.to_owned()) }
}
fn checked(v: Vec<f64>) -> Result<Vec<f64>> {
    ensure(v.iter().all(|x| x.is_finite()), "数值解非有限")?;
    Ok(v)
}
#[inline]
fn axpy(a: &mut [f64], b: &[f64], k: f64) {
    debug_assert_eq!(a.len(), b.len());
    for (x, y) in a.iter_mut().zip(b) {
        *x += k * y
    }
}
#[inline]
fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).fold(0., |s, (x, y)| s + x * y)
}
mod ports;
pub use ports::Ports;
mod system;
mod wide;
pub use linear::{Factor as Lu, cholesky};
pub use system::transient as integrate;
impl Solver {
    pub fn harmonic(&self, hz: f64, excitation: &[f64], adjoint: bool) -> Result<Vec<f64>> {
        linear::harmonic(
            &self.system.a,
            &self.system.e,
            excitation,
            self.state.len() as u32,
            hz,
            adjoint,
        )
    }
}
mod stream;
pub use stream::{Stream, mul};
mod modes;
pub use modes::Feedback;
