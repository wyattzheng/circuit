//! Partial-pivot LU extracted from AM-Bench native/src/linear.rs.
use circuit_core::Result;
fn ensure(ok: bool, message: &str) -> Result<()> {
    if ok { Ok(()) } else { Err(message.into()) }
}
fn axpy(a: &mut [f64], b: &[f64], k: f64) {
    debug_assert_eq!(a.len(), b.len());
    for (x, y) in a.iter_mut().zip(b) {
        *x += k * y
    }
}
pub struct Factor {
    a: Vec<f64>,
    piv: Vec<usize>,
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
