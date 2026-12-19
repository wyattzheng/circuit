/// A scoped net voltage or an explicitly introduced branch current.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Var {
    Voltage(String),
    Current(String),
}

impl Var {
    pub fn voltage(name: &str) -> Self {
        Self::Voltage(name.to_owned())
    }
    pub fn ground(&self) -> bool {
        matches!(self,Self::Voltage(net) if net=="0")
    }
}

/// Additive terms of A x + E dx/dt = b. A drive is independently addressable by instance path.
pub trait Stamp {
    /// Spectral density per hertz projected onto the forcing vector.
    fn noise(&mut self, id: &str, row: &[(Var, f64)], density: f64);
    fn thermal(&mut self, id: &str, row: &[(Var, f64)], loss: f64) {
        self.noise(id, row, 4. * 1.380649e-23 * 298.15 * loss);
    }
    /// Each pair is a voltage input and its conjugate current output.
    /// Empty initial conditions designate a purely incremental port.
    fn law(
        &mut self,
        id: &str,
        pairs: &[(Var, Var)],
        model: std::rc::Rc<dyn crate::PortLaw>,
        initial: &[f64],
    );
    fn a(&mut self, row: &Var, col: &Var, value: f64);
    fn e(&mut self, row: &Var, col: &Var, value: f64);
    fn drive(&mut self, row: &Var, source: &str, scale: f64, dc: f64);
}
