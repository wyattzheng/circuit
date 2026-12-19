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
    fn a(&mut self, row: &Var, col: &Var, value: f64);
    fn e(&mut self, row: &Var, col: &Var, value: f64);
    fn drive(&mut self, row: &Var, source: &str, scale: f64, dc: f64);
}
