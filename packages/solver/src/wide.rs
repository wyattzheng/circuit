//! Trapezoidal integration with feedback from the last committed solution.
use crate::{Ports, Result, Stream, axpy, checked, dot, ensure};
// Column-major transition. Keep the original accumulation order for feedback.
#[inline]
fn advance(f: &[f64], x: &[f64], a: &mut [f64]) {
    let n = x.len();
    let mut i = 0;
    while i + 4 <= n {
        let (p, tail) = f[i * n..(i + 4) * n].split_at(n);
        let (q, tail) = tail.split_at(n);
        let (r, s) = tail.split_at(n);
        let (h, j, k, l) = (x[i], x[i + 1], x[i + 2], x[i + 3]);
        for z in 0..n {
            a[z] = a[z] + p[z] * h + q[z] * j + r[z] * k + s[z] * l
        }
        i += 4;
    }
    for j in i..n {
        axpy(a, &f[j * n..(j + 1) * n], x[j])
    }
}

impl Stream {
    pub fn history_len(&self) -> usize {
        self.n + self.m + self.blocks.len() * 2
    }
    /// The callback receives the last committed state and adds sampled drives
    /// to this tick's projected right-hand side. It never observes a trial step.
    pub fn run(
        &self,
        sources: &[f64],
        clock: &[f64],
        count: usize,
        obs: &[f64],
        history: &[f64],
        mut load: impl FnMut(usize, &[f64], &mut [f64]) -> Result<()>,
    ) -> Result<Vec<f64>> {
        let (n, m, steps) = (self.n, self.m, clock.len());
        ensure(
            n > 0
                && obs.len() % n == 0
                && steps.checked_mul(n) == Some(sources.len())
                && count > 0
                && count <= steps
                && count * (obs.len() / n) <= 64000000
                && (history.is_empty() || history.len() == self.history_len()),
            "采集维度不符",
        )?;
        let mut ports = Ports::new(self, m, &self.z, self.step)?;
        let first = steps - count;
        let mut a = vec![0.; n];
        let mut x = a.clone();
        let mut u = vec![0.; m];
        let mut b = u.clone();
        let mut e = u.clone();
        let start = if history.is_empty() {
            1
        } else {
            x.copy_from_slice(&history[..n]);
            e.copy_from_slice(&history[n..n + m]);
            ports.history().copy_from_slice(&history[n + m..]);
            0
        };
        let mut out = vec![0.; count * (obs.len() / n)];
        for t in start..steps {
            a.copy_from_slice(&sources[t * n..(t + 1) * n]);
            load(t, &x, &mut a)?;
            advance(&self.f, &x, &mut a);
            for i in 0..m {
                axpy(&mut a, &self.v[i * n..(i + 1) * n], -e[i])
            }
            for i in 0..m {
                b[i] = dot(&self.u[i * n..(i + 1) * n], &a);
                u[i] = b[i] - dot(&self.z[i * m..(i + 1) * m], &e)
            }
            ports.advance::<false>(&b, &mut u, &mut e, clock[t])?;
            std::mem::swap(&mut a, &mut x);
            for i in 0..m {
                axpy(&mut x, &self.v[i * n..(i + 1) * n], -e[i])
            }
            if t >= first {
                for (j, r) in obs.chunks_exact(n).enumerate() {
                    out[j * count + t - first] = dot(r, &x)
                }
            }
        }
        out.extend(x);
        out.extend(e);
        out.extend_from_slice(ports.history());
        checked(out)
    }
}
