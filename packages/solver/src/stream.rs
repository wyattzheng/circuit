use crate::{Solver, dot, ensure, linear};
use circuit_core::Result;
use circuit_core::{Block, PortLaw};
use std::rc::Rc;

pub struct Stream {
    pub n: usize,
    pub m: usize,
    pub u: Vec<f64>,
    pub drives: Vec<f64>,
    pub jac: Vec<f64>,
    pub bias: Vec<f64>,
    pub(crate) blocks: Vec<Block>,
    pub(crate) current: Vec<f64>,
    pub(crate) step: f64,
    pub k: Vec<f64>,
    pub(crate) f: Vec<f64>,
    pub(crate) v: Vec<f64>,
    pub(crate) z: Vec<f64>,
}
pub fn mul(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.chunks_exact(b.len()).map(|r| dot(r, b)).collect()
}
impl Solver {
    pub fn stream(
        &self,
        fs: f64,
        carrier: f64,
        modulation: Option<(Vec<f64>, Vec<f64>, Rc<dyn PortLaw>)>,
    ) -> Result<Stream> {
        let sys = &self.system;
        let point = &sys.ports;
        let n = self.state.len();
        let step = std::f64::consts::TAU * carrier / (std::f64::consts::PI * carrier / fs).tan();
        let mut k = linear::trapezoid(&sys.a, &sys.e, n as u32, step)?;
        let mut f = k.split_off(n * n);
        f.truncate(n * n);
        for i in 0..n {
            for j in 0..i {
                f.swap(i * n + j, j * n + i)
            }
        }
        let mut u = point.u.clone();
        let mut drives = u.clone();
        let mut blocks = point.program.clone();
        if let Some((input, output, model)) = modulation {
            ensure(
                input.len() == n && output.len() == n && model.width() == 1,
                "modulation port width",
            )?;
            blocks.push(Block {
                start: point.bias.len(),
                model,
            });
            u.extend(input);
            drives.extend(output)
        }
        let m = u.len() / n;
        let width = point.bias.len();
        let mut bias = point.bias.clone();
        bias.resize(m, 0.);
        let mut jac = vec![0.; m * m];
        for (i, r) in point.jac.chunks_exact(width.max(1)).enumerate() {
            jac[i * m..i * m + width].copy_from_slice(r)
        }
        let v: Vec<_> = drives.chunks_exact(n).flat_map(|b| mul(&k, b)).collect();
        let z = u.chunks_exact(n).flat_map(|r| mul(&v, r)).collect();
        let mut current = point.current.clone();
        current.resize(m, 0.);
        Ok(Stream {
            n,
            m,
            u,
            drives,
            jac,
            bias,
            blocks,
            current,
            step,
            k,
            f,
            v,
            z,
        })
    }
}
