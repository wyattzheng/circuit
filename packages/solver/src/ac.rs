use crate::{Solver, finite, linear::Factor};
use circuit_core::{Result, Var};

#[derive(Debug, Copy, Clone)]
pub struct Response {
    pub re: f64,
    pub im: f64,
}
impl Response {
    pub fn magnitude(self) -> f64 {
        self.re.hypot(self.im)
    }
}
impl Solver {
    /// Unit phasor on one named source. Solve the real block form of A + jωE.
    pub fn ac(&self, hz: f64, source: &str, probe: &Var) -> Result<Response> {
        if !hz.is_finite() || hz < 0. {
            return Err("invalid frequency".into());
        }
        let sys = &self.system;
        let n = sys.bias.len();
        let mut m = vec![0.; 4 * n * n];
        let mut x = vec![0.; 2 * n];
        x[..n].copy_from_slice(sys.drives.get(source).ok_or("unknown drive")?);
        for i in 0..n {
            for j in 0..n {
                let k = i * n + j;
                let b = std::f64::consts::TAU * hz * sys.e[k];
                let p = i * 2 * n + j;
                m[p] = sys.a[k];
                m[p + n] = -b;
                m[p + 2 * n * n] = b;
                m[p + 2 * n * n + n] = sys.a[k];
            }
        }
        Factor::new(m, 2 * n)?.apply(&mut x);
        finite(&x)?;
        Ok(Response {
            re: sys.read(&x[..n], probe)?,
            im: sys.read(&x[n..], probe)?,
        })
    }
}
