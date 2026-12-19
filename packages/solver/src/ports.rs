//! Newton iteration in reduced port space. Both time integrators share this
//! workspace. Each local Jacobian is dense and independent of the other laws.
use crate::{Result, Stream, ensure, linear::solve_in_place};
use circuit_core::Trial;
pub struct Ports<'a> {
    pub z: &'a [f64],
    stream: &'a Stream,
    scale: f64,
    history: Vec<f64>,
    charge: Vec<f64>,
    local: Vec<f64>,
    matrix: Vec<f64>,
    jac: Vec<f64>,
    rhs: Vec<f64>,
}
impl<'a> Ports<'a> {
    pub fn new(s: &'a Stream, rows: usize, z: &'a [f64], scale: f64) -> Result<Self> {
        let m = s.m;
        ensure(
            m.checked_mul(rows) == Some(z.len()) && rows >= m && scale > 0.,
            "invalid port dimensions",
        )?;
        let n = s.blocks.len();
        let width = s.blocks.iter().map(|b| b.model.width()).max().unwrap_or(0);
        Ok(Self {
            z,
            stream: s,
            scale,
            history: vec![0.; 2 * n],
            charge: vec![0.; n],
            local: vec![0.; width + width * width],
            matrix: vec![0.; m * m],
            jac: vec![0.; m * m],
            rhs: vec![0.; m],
        })
    }
    pub fn width(&self) -> usize {
        self.stream.m
    }
    pub fn history(&mut self) -> &mut [f64] {
        &mut self.history
    }
    pub fn advance<const BDF: bool>(
        &mut self,
        free: &[f64],
        u: &mut [f64],
        e: &mut [f64],
        drive: f64,
    ) -> Result<()> {
        let s = self.stream;
        let m = s.m;
        if m == 0 {
            return Ok(());
        }
        ensure(
            free.len() >= m && u.len() == m && e.len() == m,
            "incorrect port width",
        )?;
        if BDF {
            for b in &s.blocks {
                b.model.seed(&mut u[b.start..b.start + b.model.width()])
            }
        }
        for _ in 0..if BDF { 96 } else { 60 } {
            for (idx, b) in s.blocks.iter().enumerate() {
                let a = b.start;
                let w = b.model.width();
                let range = a..a + w;
                let local = &mut self.local[..w + w * w];
                self.charge[idx] = b.model.incremental(
                    Trial {
                        bias: &s.bias[range.clone()],
                        current: &s.current[range.clone()],
                        delta: &u[range.clone()],
                        scale: self.scale,
                        history: self.history[2 * idx],
                        drive,
                    },
                    local,
                );
                for i in 0..w {
                    let row = a + i;
                    let mut t = if BDF { local[i] } else { 0. };
                    for j in range.clone() {
                        let k = row * m + j;
                        self.jac[k] = local[w + i * w + j - a] - s.jac[k];
                        let y = s.jac[k] * u[j];
                        if BDF { t -= y } else { t += y }
                    }
                    e[row] = if BDF { t } else { local[i] - t };
                }
            }
            let mut norm = 0f64;
            for i in 0..m {
                let delta = u[i] - free[i];
                let mut r = if BDF { delta } else { 0. };
                for j in 0..m {
                    r += self.z[i * m + j] * e[j]
                }
                if !BDF {
                    r += delta
                }
                ensure(r.abs() < 1e8, "nonlinear residual limit")?;
                self.rhs[i] = r;
                norm = norm.max(r.abs());
            }
            if norm < if BDF { 2e-9 } else { 2e-10 } {
                for (q, pair) in self.charge.iter().zip(self.history.chunks_exact_mut(2)) {
                    pair[0] = if BDF {
                        (4. * q - pair[1]) / 3.
                    } else {
                        2. * q - pair[0]
                    };
                    pair[1] = *q;
                }
                return Ok(());
            }
            self.matrix.fill(0.);
            for i in 0..m {
                let h = &mut self.matrix[i * m..(i + 1) * m];
                h[i] = 1.;
                for b in &s.blocks {
                    let range = b.start..b.start + b.model.width();
                    for k in range.clone() {
                        let z = self.z[i * m + k];
                        for j in range.clone() {
                            h[j] += z * self.jac[k * m + j]
                        }
                    }
                }
            }
            solve_in_place(&mut self.matrix, &mut self.rhs)?;
            let mut damping = 1f64;
            for b in &s.blocks {
                damping = damping.max(
                    b.model
                        .damping(&self.rhs[b.start..b.start + b.model.width()], BDF),
                )
            }
            for i in 0..m {
                u[i] -= self.rhs[i] / damping
            }
        }
        Err("非线性端口未收敛".into())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn pivot_and_reject_singular() {
        let mut r = [-1., 8., 2.];
        super::solve_in_place(&mut [0., 1., 0., 3., 1., 1., 0., 4., 2.], &mut r).unwrap();
        assert_eq!(r, [2., -1., 3.]);
        assert!(super::solve_in_place(&mut [0.; 64], &mut [1.; 8]).is_err());
    }
}
