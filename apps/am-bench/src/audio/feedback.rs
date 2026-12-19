#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
mod lane {
    use core::arch::wasm32::*;
    pub type Pair = v128;
    pub use core::arch::wasm32::{
        f64x2 as pair, f64x2_add as add, f64x2_mul as mul, f64x2_splat as splat, f64x2_sub as sub,
    };
    #[inline(always)]
    pub fn flip(x: Pair) -> Pair {
        i64x2_shuffle::<1, 0>(x, x)
    }
    #[inline(always)]
    pub fn unpack(x: Pair) -> [f64; 2] {
        [f64x2_extract_lane::<0>(x), f64x2_extract_lane::<1>(x)]
    }
}
#[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
mod lane {
    pub type Pair = [f64; 2];
    #[inline(always)]
    pub fn pair(a: f64, b: f64) -> Pair {
        [a, b]
    }
    #[inline(always)]
    pub fn splat(a: f64) -> Pair {
        [a, a]
    }
    #[inline(always)]
    pub fn add(a: Pair, b: Pair) -> Pair {
        [a[0] + b[0], a[1] + b[1]]
    }
    #[inline(always)]
    pub fn mul(a: Pair, b: Pair) -> Pair {
        [a[0] * b[0], a[1] * b[1]]
    }
    #[inline(always)]
    pub fn sub(a: Pair, b: Pair) -> Pair {
        [a[0] - b[0], a[1] - b[1]]
    }
    #[inline(always)]
    pub fn flip(x: Pair) -> Pair {
        [x[1], x[0]]
    }
    #[inline(always)]
    pub fn unpack(x: Pair) -> Pair {
        x
    }
}
use lane::*;

// Each mode holds two real states or the two components of a complex mode.
// Seven SIMD pairs cover up to eight nonlinear and six measurement ports.
type Outputs = [Pair; 7];

struct Mode<const M: usize> {
    state: Pair,
    a: Pair,
    b: Pair,
    input: [Pair; M],
    output: [Outputs; 2],
}

impl<const M: usize> Mode<M> {
    #[inline(always)]
    fn advance(&self, x: Pair) -> Pair {
        add(mul(self.a, x), mul(self.b, flip(x)))
    }
    #[inline(always)]
    fn project(&self, v: &mut Outputs, x: Pair) {
        let [u, w] = unpack(x);
        for k in 0..(M + 6).div_ceil(2) {
            v[k] = sub(v[k], mul(self.output[0][k], splat(u)));
            v[k] = sub(v[k], mul(self.output[1][k], splat(w)));
        }
    }
}

pub struct Feedback<const M: usize> {
    modes: Vec<Mode<M>>,
}

impl<const M: usize> Feedback<M> {
    pub fn new(decay: &[f64], inject: &[f64], observe: &[f64]) -> Self {
        let mut modes = Vec::with_capacity(decay.len() / 4);
        let width = M + 6;
        for (i, r) in decay.chunks_exact(4).enumerate() {
            let base = 2 * i;
            let mode = Mode {
                state: splat(0.),
                a: pair(r[0], r[2]),
                b: pair(r[1], r[3]),
                input: std::array::from_fn(|k| {
                    pair(inject[base * M + k], inject[(base + 1) * M + k])
                }),
                output: std::array::from_fn(|k| {
                    let row = &observe[(base + k) * width..(base + k + 1) * width];
                    std::array::from_fn(|j| {
                        pair(
                            row.get(2 * j).copied().unwrap_or(0.),
                            row.get(2 * j + 1).copied().unwrap_or(0.),
                        )
                    })
                }),
            };
            modes.push(mode);
        }
        Self { modes }
    }

    /// e is the previous tick's excess current (zero at startup). Apply B e
    /// before observing C x, then cache A x. The arithmetic order within
    /// each state and port matches separate project and update passes.
    #[inline(always)]
    pub fn step(&mut self, v: &mut [f64; 14], e: &[f64; M]) {
        let width = (M + 6).div_ceil(2);
        let mut out = [splat(0.); 7];
        for j in 0..width {
            out[j] = pair(v[2 * j], v[2 * j + 1]);
        }
        for mode in &mut self.modes {
            let mut x = mode.state;
            for k in 0..M {
                x = add(x, mul(mode.input[k], splat(e[k])));
            }
            mode.project(&mut out, x);
            mode.state = mode.advance(x);
        }
        for j in 0..width {
            [v[2 * j], v[2 * j + 1]] = unpack(out[j]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compare<const M: usize>() {
        let width = M + 6;
        let decay = [
            0.9, 0.2, 0.9, -0.2, 0.96, 0., 0.82, 0., 0.975, 0.02, 0.975, -0.02,
        ];
        let input: Vec<_> = (0..6 * M).map(|i| (i as f64 - 4.) / 13.).collect();
        let output: Vec<_> = (0..6 * width).map(|i| (i as f64 - 12.) / 27.).collect();
        let mut model = Feedback::<M>::new(&decay, &input, &output);
        let mut states = [0.; 6];
        let mut previous = [0.; M];
        for i in 0..513 {
            let e = std::array::from_fn(|k| match i % 19 {
                0 | 5 => (k + 1) as f64,
                1 | 6 => -0.5,
                _ => 0.,
            });
            let mut v = [0.3; 14];
            let mut expected = v;
            let prior = states;
            model.step(&mut v, &previous);
            for p in 0..6 {
                for k in 0..width {
                    expected[k] -= output[p * width + k] * prior[p]
                }
                states[p] = decay[2 * p] * prior[p] + decay[2 * p + 1] * prior[p ^ 1];
                for k in 0..M {
                    states[p] += input[p * M + k] * e[k]
                }
            }
            assert_eq!(&v[..width], &expected[..width], "RF tick {i}");
            previous = e;
        }
    }
    #[test]
    fn paired_feedback_matches_scalar_accumulation() {
        compare::<3>();
        compare::<4>();
        compare::<5>();
        compare::<6>();
        compare::<7>();
        compare::<8>();
    }
}
