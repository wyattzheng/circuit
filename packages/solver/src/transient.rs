use crate::{Solver, finite, linear::Factor};
use circuit_core::{Result, Var};

/// One additive input sample per step (relative to DC). The previous accepted
/// sample supplies the left endpoint in the trapezoidal rule.
pub struct Window<'a> {
    pub dt: f64,
    pub source: &'a str,
    pub samples: &'a [f64],
}

impl Solver {
    /// Return one observation per right endpoint. Commit only after a complete window.
    pub fn advance(&mut self, w: Window<'_>, probe: &Var) -> Result<Vec<f64>> {
        if w.dt <= 0.
            || !w.dt.is_finite()
            || w.samples.is_empty()
            || self.dt.is_some_and(|dt| dt != w.dt)
        {
            return Err("invalid window or changed integration step".into());
        }
        let sys = &self.system;
        if !sys.ports.program.is_empty() {
            return Err("nonlinear circuits require an implicit port solve".into());
        }
        sys.read(&self.state, probe)?;
        let drive = sys.drives.get(w.source).ok_or("unknown drive")?;
        let steps = self
            .steps
            .checked_add(w.samples.len() as u64)
            .ok_or("clock overflow")?;
        finite(&[steps as f64 * w.dt])?;
        let n = self.state.len();
        let matrix = |sign: f64| {
            sys.e
                .iter()
                .zip(&sys.a)
                .map(|(e, a)| 2. * e / w.dt + sign * a)
                .collect::<Vec<_>>()
        };
        let factor = Factor::new(matrix(1.), n)?;
        let history = matrix(-1.);
        let mut x = self.state.clone();
        let mut previous = self.rhs.clone();
        let mut next = vec![0.; n];
        let mut values = Vec::with_capacity(w.samples.len());
        for &sample in w.samples {
            for (j, row) in history.chunks_exact(n).enumerate() {
                let rhs = sys.bias[j] + drive[j] * sample;
                next[j] = previous[j] + rhs + row.iter().zip(&x).map(|(a, b)| a * b).sum::<f64>();
                previous[j] = rhs;
            }
            factor.apply(&mut next);
            finite(&next)?;
            std::mem::swap(&mut x, &mut next);
            values.push(sys.read(&x, probe)?);
        }
        self.state = x;
        self.rhs = previous;
        self.steps = steps;
        self.dt = Some(w.dt);
        Ok(values)
    }
}

impl Solver {
    /// Discharge all storage and start with the independent drives off.
    /// The next step ramps each drive to its DC value plus the first sample.
    pub fn start_from_rest(&mut self) {
        self.state.fill(0.);
        self.rhs.fill(0.);
        self.steps = 0;
        self.dt = None;
    }
}
