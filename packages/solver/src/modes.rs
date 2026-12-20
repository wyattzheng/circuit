//! Balanced inverse pencil and biorthogonal residues. The Schur basis is
//! unitary. Left and right vectors inside the triangular basis are obtained
//! by substitution, avoiding a second independent eigenvector ordering.
use crate::{Factor, Result, Solver, Stream, dot, ensure, mul};
use nalgebra::{Complex, DMatrix, DVector, linalg::Schur};
use std::f64::consts::TAU;
type C = Complex<f64>;
fn pencil(s: &Solver, shift: f64) -> Result<(DMatrix<C>, Vec<f64>, Factor)> {
    let n = s.state.len();
    let sys = &s.system;
    let lu = Factor::new(
        sys.a
            .iter()
            .zip(&sys.e)
            .map(|(a, e)| a + shift * e)
            .collect(),
        n,
    )?;
    let mut m = DMatrix::from_row_slice(n, n, &sys.e);
    for mut col in m.column_iter_mut() {
        lu.apply(col.as_mut_slice())
    }
    let mut scale = vec![1.; n];
    for _ in 0..32 {
        let mut changed = false;
        for i in 0..n {
            let (mut r, mut c) = (0., 0.);
            for j in 0..n {
                if j != i {
                    r += m[(i, j)].abs();
                    c += m[(j, i)].abs()
                }
            }
            if r * c == 0. {
                continue;
            }
            let f = 2f64.powf(((r / c).log2() / 2.).round());
            if c * f + r / f >= 0.95 * (r + c) {
                continue;
            }
            for j in 0..n {
                m[(i, j)] /= f;
                m[(j, i)] *= f
            }
            scale[i] *= f;
            changed = true
        }
        if !changed {
            break;
        }
    }
    Ok((m.map(|x| C::new(x, 0.)), scale, lu))
}
#[derive(Default)]
pub struct Feedback {
    pub z: Vec<f64>,
    pub decay: Vec<f64>,
    pub inject: Vec<f64>,
    pub observe: Vec<f64>,
}
impl Feedback {
    fn pad(&mut self, m: usize, h: usize) {
        if self.decay.len() % 4 != 0 {
            self.decay.extend([0., 0.]);
            self.inject.extend(vec![0.; m]);
            self.observe.extend(vec![0.; h])
        }
    }
}
impl Solver {
    pub fn feedback(&self, w: &Stream, ports: &[f64], fs: f64) -> Result<Feedback> {
        let n = w.n;
        let m = w.m;
        let h = ports.len() / n;
        ensure(
            self.state.len() == n && ports.len() == h * n,
            "invalid reduced system",
        )?;
        let (a, scale, lu) = pencil(self, 0.)?;
        let (q, t) = Schur::try_new(a, f64::EPSILON, 30000)
            .ok_or("Schur decomposition failed")?
            .unpack();
        let mut x = w.drives.clone();
        for v in x.chunks_exact_mut(n) {
            lu.apply(v)
        }
        let mut out = Feedback {
            z: ports.chunks_exact(n).flat_map(|r| mul(&x, r)).collect(),
            ..Default::default()
        };
        for k in 0..n {
            let root = t[(k, k)];
            let r = root.re;
            let i = if root.im.abs() < 1e-8 * root.norm() {
                0.
            } else {
                root.im
            };
            let norm = r * r + i * i;
            let omega = i / norm;
            if i < 0. || norm.sqrt() < 1. / (TAU * 20e6) || omega > TAU * (0.46 * fs).min(6e6) {
                continue;
            }
            if r <= 0. {
                return Err("unstable pole in audio feedback".into());
            }
            let mut right = DVector::zeros(n);
            let mut left = DVector::zeros(n);
            right[k] = C::new(1., 0.);
            left[k] = right[k];
            for j in (0..k).rev() {
                let den = root - t[(j, j)];
                if den.norm() > 1e-13 * root.norm() {
                    right[j] = (j + 1..=k).map(|l| t[(j, l)] * right[l]).sum::<C>() / den
                }
            }
            for j in k + 1..n {
                let den = root - t[(j, j)];
                if den.norm() > 1e-13 * root.norm() {
                    left[j] = (k..j).map(|l| left[l] * t[(l, j)]).sum::<C>() / den
                }
            }
            let a = &q * right;
            let b = &q * left.conjugate();
            let project = |basis: &[f64], u: &DVector<C>, dual: bool| {
                let v: Vec<_> = (0..n)
                    .map(|j| {
                        if dual {
                            u[j].conj() / scale[j] * if i != 0. { 2. } else { 1. }
                        } else {
                            u[j] * scale[j]
                        }
                    })
                    .collect();
                let re: Vec<_> = v.iter().map(|z| z.re).collect();
                let im: Vec<_> = v.iter().map(|z| z.im).collect();
                basis
                    .chunks_exact(n)
                    .map(|z| C::new(dot(z, &re), dot(z, &im)))
                    .collect::<Vec<_>>()
            };
            let read = project(ports, &a, false);
            let drive = project(&x, &b, true);
            let peak = |v: &[C]| v.iter().map(|x| x.norm()).fold(0., f64::max);
            if peak(&read) * peak(&drive) * norm.sqrt() / r < 1e-5 {
                continue;
            }
            let warp = if omega > 0. {
                omega / (omega / (2. * fs)).tan()
            } else {
                2. * fs
            };
            let alpha = C::new(1. + warp * r, warp * i).inv();
            let g = (alpha - alpha * alpha) * 2.;
            for (j, a) in read.iter().enumerate() {
                for (l, b) in drive.iter().enumerate() {
                    out.z[j * m + l] += ((alpha - 1.) * a * b).re
                }
            }
            if i > 0. {
                out.pad(m, h)
            }
            out.decay.extend([1. - 2. * alpha.re, 2. * alpha.im]);
            out.inject.extend(drive.iter().map(|x| (g * x).re));
            out.observe.extend(read.iter().map(|x| x.re));
            if i > 0. {
                out.decay.extend([1. - 2. * alpha.re, -2. * alpha.im]);
                out.inject.extend(drive.iter().map(|x| (g * x).im));
                out.observe.extend(read.iter().map(|x| -x.im))
            }
        }
        out.pad(m, h);
        Ok(out)
    }
}
impl Solver {
    /// Rightmost finite pole in Hz. Two shifts resolve the slow leakage and RF
    /// time constants separately without inverting a singular storage matrix.
    pub fn rightmost_pole(&self) -> Result<f64> {
        Ok(self
            .small_signal_poles()?
            .iter()
            .map(|p| p.0)
            .fold(f64::NEG_INFINITY, f64::max))
    }

    /// Finite poles below 2 GHz as (growth rate / 2π, signed frequency) in Hz.
    /// A positive real part describes startup at the bias point. Large-signal
    /// amplitude and frequency must still be found by transient integration.
    pub fn small_signal_poles(&self) -> Result<Vec<(f64, f64)>> {
        let mut poles = Vec::new();
        for shift in [0., 1e8] {
            let (a, _, _) = pencil(self, shift)?;
            // Zero storage columns are algebraic constraints. Their eigenvalues
            // are exactly zero in the inverse pencil, so deflate them before QR.
            let active: Vec<_> = (0..a.ncols())
                .filter(|&j| a.column(j).iter().any(|v| v.re != 0.))
                .collect();
            let block = a.select_rows(&active).select_columns(&active);
            let mut roots = None;
            for eps in [f64::EPSILON, 1e-13, 1e-11] {
                if let Some(schur) = Schur::try_new(block.clone(), eps, 1800) {
                    roots = Some(schur.unpack().1.diagonal());
                    break;
                }
            }
            let roots = roots.ok_or_else(|| format!("pole calculation failed at {shift}"))?;
            for z in roots.iter() {
                if z.norm() == 0. {
                    continue;
                }
                let pole = (C::new(shift, 0.) - z.inv()) / TAU;
                if (shift == 0. && pole.norm() < 5e6)
                    || (shift > 0. && (5e6..2e9).contains(&pole.norm()))
                {
                    poles.push((pole.re, pole.im))
                }
            }
        }
        Ok(poles)
    }
}
