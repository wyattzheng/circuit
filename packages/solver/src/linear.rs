//! Dense row-major operators. No topology or device names cross this boundary.
use crate::Result;
use crate::{axpy, checked, ensure};

pub struct Factor {
    pub a: Vec<f64>,
    pub piv: Vec<usize>,
}
impl Factor {
    pub fn new(mut a: Vec<f64>, n: usize) -> Result<Self> {
        ensure(n > 0 && a.len() == n * n, "LU 维度不符")?;
        crate::finite(&a)?;
        let mut piv = Vec::with_capacity(n);
        for k in 0..n {
            let mut p = k;
            for j in k + 1..n {
                if a[j * n + k].abs() > a[p * n + k].abs() {
                    p = j
                }
            }
            ensure(
                a[p * n + k].is_finite() && a[p * n + k] != 0.,
                "奇异电路矩阵",
            )?;
            piv.push(p);
            if k != p {
                for i in 0..n {
                    a.swap(k * n + i, p * n + i)
                }
            }
            let (head, tail) = a.split_at_mut((k + 1) * n);
            let row = &head[k * n..];
            for r in tail.chunks_exact_mut(n) {
                if r[k] != 0. {
                    r[k] /= row[k];
                    let s = r[k];
                    axpy(&mut r[k + 1..], &row[k + 1..], -s)
                }
            }
        }
        Ok(Self { a, piv })
    }
    pub fn apply(&self, x: &mut [f64]) {
        for (k, &p) in self.piv.iter().enumerate() {
            x.swap(k, p)
        }
        triangular(&self.a, x);
    }
}
fn triangular(a: &[f64], x: &mut [f64]) {
    let n = x.len();
    for k in 0..n {
        for j in 0..k {
            x[k] -= a[k * n + j] * x[j]
        }
    }
    for k in (0..n).rev() {
        for j in k + 1..n {
            x[k] -= a[k * n + j] * x[j]
        }
        x[k] /= a[k * n + k]
    }
}

pub fn cholesky(p: &[f64], rhs: &[f64], n: u32) -> Result<Vec<f64>> {
    let n = n as usize;
    ensure(
        n > 0 && p.len() == n * n && rhs.len() % n == 0,
        "静电矩阵维度不符",
    )?;
    let mut a = p.to_vec();
    let mut b = rhs.to_vec();
    let m = b.len() / n;
    for i in 0..n {
        let (prev, cur) = b.split_at_mut(i * m);
        let q = &mut cur[..m];
        for k in 0..i {
            let mut t = a[i * n + k];
            for j in 0..k {
                t -= a[i * n + j] * a[k * n + j]
            }
            let w = t / a[k * n + k];
            a[i * n + k] = w;
            axpy(q, &prev[k * m..(k + 1) * m], -w)
        }
        let mut s = a[i * n + i];
        for k in 0..i {
            s -= a[i * n + k] * a[i * n + k]
        }
        ensure(s > 0., "静电势矩阵非正定，请检查导体是否重合")?;
        a[i * n + i] = s.sqrt();
        for v in q {
            *v /= a[i * n + i]
        }
    }
    for i in (0..n).rev() {
        let (prev, next) = b.split_at_mut((i + 1) * m);
        let q = &mut prev[i * m..];
        for k in i + 1..n {
            axpy(q, &next[(k - i - 1) * m..(k - i) * m], -a[k * n + i])
        }
        for v in q {
            *v /= a[i * n + i]
        }
    }
    checked(b)
}

pub fn trapezoid(a: &[f64], e: &[f64], n: u32, k: f64) -> Result<Vec<f64>> {
    let n = n as usize;
    ensure(
        n > 0 && a.len() == n * n && e.len() == n * n && k.is_finite() && k > 0.,
        "无效时钟或矩阵",
    )?;
    let mut y = a.to_vec();
    axpy(&mut y, e, k);
    let lu = Factor::new(y, n)?;
    let mut ans = vec![0.; 2 * n * n + 1];
    ans[2 * n * n] = k;
    let (gain, f) = ans.split_at_mut(n * n);
    let mut b = vec![0.; n];
    for j in 0..n {
        b.fill(0.);
        b[j] = 1.;
        lu.apply(&mut b);
        f[j * n + j] = 1.;
        for i in 0..n {
            gain[i * n + j] = b[i]
        }
    }
    for i in 0..n {
        let row = &mut f[i * n..(i + 1) * n];
        for j in 0..n {
            let s = gain[i * n + j];
            if s != 0. {
                axpy(row, &a[j * n..(j + 1) * n], -2. * s)
            }
        }
    }
    checked(ans)
}

pub fn harmonic(
    a: &[f64],
    e: &[f64],
    rhs: &[f64],
    n: u32,
    hz: f64,
    transpose: bool,
) -> Result<Vec<f64>> {
    let n = n as usize;
    ensure(
        n > 0 && a.len() == n * n && e.len() == n * n && rhs.len() % n == 0 && hz.is_finite(),
        "交流矩阵维度不符",
    )?;
    let count = rhs.len() / n;
    let stop = n + count;
    let w = std::f64::consts::TAU * hz;
    let mut r = vec![0.; n * stop];
    let mut s = r.clone();
    for i in 0..n {
        for j in 0..n {
            let q = if transpose { j * n + i } else { i * n + j };
            r[i * stop + j] = a[q];
            s[i * stop + j] = w * e[q]
        }
        for j in 0..count {
            r[i * stop + n + j] = rhs[j * n + i]
        }
    }
    for k in 0..n {
        let mut best = 0.;
        let mut p = k;
        for i in k..n {
            let l = i * stop + k;
            let mag = r[l] * r[l] + s[l] * s[l];
            if mag > best {
                best = mag;
                p = i
            }
        }
        ensure(best > 0., "交流网络矩阵奇异")?;
        let start = k * stop;
        if p != k {
            for j in k..stop {
                r.swap(start + j, p * stop + j);
                s.swap(start + j, p * stop + j)
            }
        }
        let x = r[start + k] / best;
        let y = -s[start + k] / best;
        let (aa, c) = r[start..].split_at_mut(stop);
        let (bb, d) = s[start..].split_at_mut(stop);
        for j in k + 1..stop {
            let t = aa[j] * x - bb[j] * y;
            bb[j] = aa[j] * y + bb[j] * x;
            aa[j] = t
        }
        for (cr, ci) in c.chunks_exact_mut(stop).zip(d.chunks_exact_mut(stop)) {
            let (u, v) = (cr[k], ci[k]);
            if u == 0. && v == 0. {
                continue;
            }
            for j in k + 1..stop {
                cr[j] -= aa[j] * u - bb[j] * v;
                ci[j] -= aa[j] * v + bb[j] * u
            }
        }
    }
    let mut out = vec![0.; 2 * rhs.len()];
    for (l, chunk) in out.chunks_exact_mut(2 * n).enumerate() {
        let (re, im) = chunk.split_at_mut(n);
        for i in (0..n).rev() {
            let mut x = r[i * stop + n + l];
            let mut y = s[i * stop + n + l];
            for j in i + 1..n {
                let p = i * stop + j;
                x -= r[p] * re[j] - s[p] * im[j];
                y -= r[p] * im[j] + s[p] * re[j]
            }
            re[i] = x;
            im[i] = y
        }
    }
    checked(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pivoted_factor_is_reusable() {
        let lu = Factor::new(vec![0., 2., 1., 3.], 2).unwrap();
        for (mut b, want) in [([4., 7.], [1., 2.]), ([0., -1.], [-1., 0.])] {
            lu.apply(&mut b);
            assert_eq!(b, want);
        }
    }
    #[test]
    fn rejects_singular_factor() {
        assert!(Factor::new(vec![1., 2., 2., 4.], 2).is_err());
    }
}

// Reuse the caller's Newton workspace for a single right hand side.
pub(crate) fn solve_in_place(a: &mut [f64], rhs: &mut [f64]) -> Result<()> {
    let n = rhs.len();
    for i in 0..n {
        let mut p = i;
        for j in i + 1..n {
            if a[j * n + i].abs() > a[p * n + i].abs() {
                p = j
            }
        }
        ensure(a[p * n + i].abs() >= 1e-20, "奇异端口")?;
        if p != i {
            for k in i..n {
                a.swap(p * n + k, i * n + k)
            }
            rhs.swap(p, i)
        }
        let (left, right) = a.split_at_mut((i + 1) * n);
        let row = &left[i * n..];
        for (j, r) in right.chunks_exact_mut(n).enumerate() {
            let x = r[i] / row[i];
            axpy(&mut r[i + 1..], &row[i + 1..], -x);
            rhs[i + 1 + j] -= x * rhs[i]
        }
    }
    for i in (0..n).rev() {
        for k in i + 1..n {
            rhs[i] -= a[i * n + k] * rhs[k]
        }
        rhs[i] /= a[i * n + i]
    }
    Ok(())
}
