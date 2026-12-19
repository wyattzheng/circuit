//! Block BDF2 charge integration with a reduced state transition.
//! The caller owns the input buffers for the entire synchronous block.
use circuit_core::Result;
use circuit_solver::Ports;
fn ensure(ok: bool, msg: &str) -> Result<()> {
    ok.then_some(()).ok_or_else(|| msg.to_string())
}

#[allow(clippy::too_many_arguments)]
pub fn listen(
    shape: &[u32],
    env: &[f32],
    osc: &[f32],
    spur: &[f32],
    noise: &[f32],
    pick: &[i32],
    circuit: &circuit_solver::Stream,
    step: f64,
    z: &[f64],
    decay: &[f64],
    inject: &[f64],
    observe: &[f64],
    lo: &[f64],
) -> Result<Vec<f64>> {
    ensure(shape.len() == 5, "试听参数不符")?;
    let (n, up, w, l, m) = (
        shape[0] as usize,
        shape[1] as usize,
        shape[2] as usize,
        shape[3] as usize,
        shape[4] as usize,
    );
    ensure(m == circuit.m, "incorrect stream width")?;
    let ports = Ports::new(circuit, m + 6, z, step)?;
    ensure(
        (512..=131072).contains(&n) && matches!(up, 512 | 1024 | 2048) && l <= 8192 && l % 2 == 0,
        "试听维度不符",
    )?;
    let span = 16 * up;
    let h = m + 6;
    let bank = 4 * span * h;
    ensure(
        (8 * n).checked_mul(h).and_then(|size| size.checked_mul(w)) == Some(env.len())
            && (span * 2).checked_mul(w) == Some(osc.len())
            && spur.len() == 20 * span * h
            && noise.len() % bank == 0
            && pick.len() >= (n + 352).div_ceil(32) + 1
            && pick
                .iter()
                .all(|&i| i >= 0 && (i as usize) < noise.len() / bank)
            && decay.len() == 2 * l
            && inject.len() == l * m
            && observe.len() == l * h
            && lo.len() == span,
        "试听输入长度不符",
    )?;
    let a = Stream {
        n,
        up,
        w,
        l,
        ports,
        env,
        osc,
        spur,
        noise,
        pick,
        decay,
        inject,
        observe,
        lo,
    };
    match m {
        3 => a.run::<3>(),
        4 => a.run::<4>(),
        5 => a.run::<5>(),
        6 => a.run::<6>(),
        7 => a.run::<7>(),
        8 => a.run::<8>(),
        _ => a.run::<0>(),
    }
}
struct Stream<'a> {
    n: usize,
    up: usize,
    w: usize,
    l: usize,
    ports: Ports<'a>,
    env: &'a [f32],
    osc: &'a [f32],
    spur: &'a [f32],
    noise: &'a [f32],
    pick: &'a [i32],
    decay: &'a [f64],
    inject: &'a [f64],
    observe: &'a [f64],
    lo: &'a [f64],
}
impl Stream<'_> {
    fn run<const M: usize>(mut self) -> Result<Vec<f64>> {
        let (n, up, w, l) = (self.n, self.up, self.w, self.l);
        let m = if M == 0 { self.ports.width() } else { M };
        let h = m + 6;
        let span = 16 * up;
        let half = 2 * span;
        let dec = up / 4;
        let stride = w * 2 * h;
        let skip = 320;
        let len = 4 * (n + skip + 32);
        let mut trace = vec![0.; 3 * len];
        let mut feedback = (M != 0)
            .then(|| super::feedback::Feedback::<M>::new(self.decay, self.inject, self.observe));
        let mut state = vec![0.; l];
        let mut x = vec![0.; stride];
        let mut dx = x.clone();
        let mut sums = [0.; 12];
        let mut delay = vec![0.; 12 * dec];
        let mut v = vec![0.; h.max(14)];
        let mut e = vec![0.; m];
        let mut u = e.clone();

        for j in 0..len {
            let t = j * dec;
            let k0 = t % half;
            let window = t / half;
            let mut na = h * (2 * half * self.pick[window] as usize + k0 + half);
            let mut nb = h * (2 * half * self.pick[window + 1] as usize + k0);
            let mut sp = h * (t % (span * 20));
            let mut o = 2 * (t % span) * w;
            let a = ((j + n * 4 - skip * 4) % (4 * n)) * stride;
            let b = if a + stride == self.env.len() {
                0
            } else {
                a + stride
            };
            for k in 0..stride {
                x[k] = self.env[a + k] as f64;
                dx[k] = (self.env[b + k] as f64 - x[k]) / dec as f64
            }
            for i in 0..dec {
                for k in 0..h {
                    v[k] = self.noise[na + k] as f64
                        + self.noise[nb + k] as f64
                        + self.spur[sp + k] as f64
                }
                na += h;
                nb += h;
                sp += h;
                for station in 0..w {
                    let (c, s) = (self.osc[o] as f64, self.osc[o + 1] as f64);
                    o += 2;
                    for k in 0..h {
                        let a = 2 * (station * h + k);
                        v[k] += c * x[a] + s * x[a + 1];
                        x[a] += dx[a];
                        x[a + 1] += dx[a + 1]
                    }
                }

                if let Some(f) = &mut feedback {
                    f.step(
                        (&mut v[..14]).try_into().unwrap(),
                        e.as_slice().try_into().unwrap(),
                    )
                } else {
                    for j in (0..l).step_by(2) {
                        let a =
                            state[j] + crate::receiver::dot(&self.inject[j * m..(j + 1) * m], &e);
                        let b = state[j + 1]
                            + crate::receiver::dot(&self.inject[(j + 1) * m..(j + 2) * m], &e);
                        axpy(&mut v[..h], &self.observe[j * h..(j + 1) * h], -a);
                        axpy(&mut v[..h], &self.observe[(j + 1) * h..(j + 2) * h], -b);
                        let r = &self.decay[2 * j..2 * j + 4];
                        state[j] = r[0] * a + r[1] * b;
                        state[j + 1] = r[2] * b + r[3] * a;
                    }
                }
                u.copy_from_slice(&v[..m]);
                self.ports
                    .advance::<true>(&v, &mut u, &mut e, self.lo[t % span + i])?;
                for k in m..h {
                    for p in 0..m {
                        v[k] -= self.ports.z[k * m + p] * e[p]
                    }
                }
                for ch in 0..3 {
                    let mut val = v[m + 3 + ch];
                    for k in 4 * ch..4 * ch + 4 {
                        let p = k * dec + i;
                        sums[k] += val - delay[p];
                        delay[p] = val;
                        val = sums[k]
                    }
                }
            }
            for ch in 0..3 {
                trace[ch * len + j] = sums[4 * ch + 3] / (dec as f64).powi(4)
            }
        }
        ensure(trace.iter().all(|v| v.is_finite()), "nonfinite output")?;
        Ok(trace)
    }
}
fn axpy(a: &mut [f64], b: &[f64], k: f64) {
    for (x, y) in a.iter_mut().zip(b) {
        *x += y * k
    }
}
