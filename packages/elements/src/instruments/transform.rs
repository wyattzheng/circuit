//! Mixed-radix transform for lengths composed of factors 2 and 5.
use std::f64::consts::TAU;
pub struct Transform(Vec<(f64, f64)>);
impl Transform {
    pub fn new(n: usize) -> Self {
        Self(
            (0..n)
                .map(|i| (TAU * i as f64 / n as f64).sin_cos())
                .collect(),
        )
    }
    pub fn apply(&self, re: &[f64], im: &[f64], a: &mut [f64], b: &mut [f64], stride: usize) {
        let len = a.len();
        if len == 1 {
            a[0] = re[0];
            b[0] = im[0];
            return;
        }
        let radix = if len % 2 == 0 { 2 } else { 5 };
        let size = len / radix;
        for i in 0..radix {
            let k = i * size;
            self.apply(
                &re[i * stride..],
                &im[i * stride..],
                &mut a[k..k + size],
                &mut b[k..k + size],
                stride * radix,
            )
        }
        for i in 0..size {
            if radix == 2 {
                let (s, c) = self.0[i * stride];
                let j = i + size;
                let x = a[j] * c - b[j] * s;
                let y = a[j] * s + b[j] * c;
                a[j] = a[i] - x;
                b[j] = b[i] - y;
                a[i] += x;
                b[i] += y;
            } else {
                let mut work = [(0., 0.); 5];
                for j in 0..5 {
                    let (mut x, mut y) = (a[i], b[i]);
                    for l in 1..5 {
                        let (s, c) = self.0[((i + j * size) * l * stride) % self.0.len()];
                        let k = i + l * size;
                        x += a[k] * c - b[k] * s;
                        y += a[k] * s + b[k] * c
                    }
                    work[j] = (x, y);
                }
                for j in 0..5 {
                    (a[i + j * size], b[i + j * size]) = work[j]
                }
            }
        }
    }
}
