//! Long programme solve. RF carrier and nonlinear ports run at 8.192 MHz.
//! The 200 MS/s oscilloscope has a separate time history.
use crate::{fixture::*, receiver::*, signals::*};
use circuit_core::Result;
use circuit_solver::mul;
mod feedback;
mod listen;
use listen::listen;
use std::f64::consts::{PI, SQRT_2, TAU};
const UP: usize = 512;
const FS: f64 = 16000. * UP as f64;
const SPAN: usize = 16 * UP;
fn sinc(x: f64) -> f64 {
    if x == 0. {
        1.
    } else {
        (PI * x).sin() / (PI * x)
    }
}
fn spline(y: &[f64]) -> impl Fn(f64) -> f64 + '_ {
    let end = y.len() - 1;
    let mut c = vec![0.; end + 1];
    let mut u = c.clone();
    let delta = |i: usize| y[i + 1] - 2. * y[i] + y[i - 1];
    c[1] = delta(1);
    c[end - 1] = delta(end - 1);
    for i in 2..end - 1 {
        u[i] = 1. / (4. - u[i - 1]);
        c[i] = (6. * delta(i) - c[i - 1]) * u[i]
    }
    for i in (2..end - 1).rev() {
        c[i] -= c[i + 1] * u[i]
    }
    c[0] = 2. * c[1] - c[2];
    c[end] = 2. * c[end - 1] - c[end - 2];
    move |t| {
        let k = (t.floor() as usize).min(end - 1);
        let b = t - k as f64;
        let a = 1. - b;
        a * y[k] + b * y[k + 1] + ((a * a * a - a) * c[k] + (b * b * b - b) * c[k + 1]) / 6.
    }
}
fn modulate(
    r: &Receiver,
    ports: &[f64],
    stations: &[Station],
    len: usize,
) -> Result<(Vec<f32>, Vec<f32>)> {
    let s = &r.solver;
    let n = s.state().len();
    let h = ports.len() / n;
    let w = stations.len();
    let mut env = vec![0.; 8 * len * w * h];
    let mut osc = vec![0.; 2 * w * SPAN];
    let base = Transform::new(len);
    let interp = Transform::new(len * 4);
    let mut a = vec![0.; 4 * len];
    let mut b = a.clone();
    let mut re = a.clone();
    let mut im = a.clone();
    let mut x = vec![0.; len];
    let mut y = x.clone();
    for (j, t) in stations.iter().enumerate() {
        let (sn, cs) = t.phase.sin_cos();
        for i in 0..len {
            let v = t.sample(i as f64 - t.delay * 16000.) * t.emf / len as f64;
            a[i] = v * cs;
            b[i] = v * sn
        }
        base.apply(&b, &a, &mut y, &mut x, 1);
        let mut grid = vec![vec![]; 2 * h];
        for k in 0..129 {
            let z = s.harmonic(
                t.frequency + (k as f64 - 64.) * 125.,
                &s.equations().drives[&t.key],
                false,
            )?;
            for (u, col) in z.chunks_exact(n).enumerate() {
                for (k, x) in mul(ports, col).into_iter().enumerate() {
                    grid[2 * k + u].push(x)
                }
            }
        }
        for k in 0..h {
            let real = spline(&grid[2 * k]);
            let imag = spline(&grid[2 * k + 1]);
            for i in 0..len {
                let freq = if i < len / 2 {
                    i as isize
                } else {
                    i as isize - len as isize
                };
                let u = 64. + 128. * freq as f64 / len as f64;
                let pos = freq.rem_euclid(4 * len as isize) as usize;
                let (g, z) = (real(u), imag(u));
                re[pos] = x[i] * g - y[i] * z;
                im[pos] = x[i] * z + y[i] * g;
                if i == len / 2 {
                    re[pos] *= 0.5;
                    im[pos] *= 0.5;
                    re[i] = re[pos];
                    im[i] = im[pos]
                }
            }
            interp.apply(&re, &im, &mut a, &mut b, 1);
            for i in 0..4 * len {
                let l = 2 * ((i * w + j) * h + k);
                env[l] = a[i] as f32;
                env[l + 1] = b[i] as f32
            }
        }
        for i in 0..SPAN {
            let (s, c) = (TAU * i as f64 * t.frequency / FS).sin_cos();
            osc[2 * (i * w + j)] = (SQRT_2 * c) as f32;
            osc[2 * (i * w + j) + 1] = (-SQRT_2 * s) as f32
        }
    }
    Ok((env, osc))
}
fn tones(r: &Receiver, ports: &[f64]) -> Result<Vec<f32>> {
    let s = &r.solver;
    let f = &r.fixture;
    let n = s.state().len();
    let h = ports.len() / n;
    let size = 20 * SPAN;
    let mut out = vec![0f32; size * h];
    let mut add = |key: &str, hz: f64, rms: f64, phase: f64| -> Result<()> {
        if rms == 0. || hz > 4e6 {
            return Ok(());
        }
        let z = s.harmonic(hz, &s.equations().drives[key], false)?;
        let a = mul(ports, &z[..n]);
        let b = mul(ports, &z[n..]);
        let step = TAU * (hz / 50.).round() / size as f64;
        for (i, row) in out.chunks_exact_mut(h).enumerate() {
            let (sn, cs) = (step * i as f64 + phase).sin_cos();
            for j in 0..h {
                row[j] = (row[j] as f64 + SQRT_2 * rms * (a[j] * cs - b[j] * sn)) as f32
            }
        }
        Ok(())
    };
    for part in &f.parts {
        let p = &part["params"];
        let key = text(part, "ref");
        let hz = num(p, "frequency");
        if part["type"] == "SynchronousBridge" {
            let v = num(p, "volt");
            let duty = v / s.voltage("power:dp:vin", "0")?;
            for k in 1..=(4e6 / hz) as i32 {
                let x = k as f64;
                let rms = SQRT_2
                    * v
                    * sinc(x * duty)
                    * sinc(x * hz * num(p, "edge_ns") * 1e-9)
                    * (-1f64).powi(k);
                add("DP.pwm", hz * x, rms, 0.)?
            }
        } else if part["type"] == "Spectrum" {
            if hz > 0. && num(p, "rms") != 0. {
                let width = num(p, "edge_ns") * 1e-9 * hz;
                for k in (1..=(4e6 / hz) as i32).step_by(2) {
                    let x = k as f64;
                    add(
                        key,
                        hz * x,
                        num(p, "rms") * (-1f64).powi((k - 1) / 2) * sinc(x * width)
                            / (x * sinc(width)),
                        0.,
                    )?
                }
            }
            for a in p["lines"].as_array().unwrap() {
                add(
                    key,
                    a[0].as_f64().unwrap(),
                    a[1].as_f64().unwrap(),
                    a[2].as_f64().unwrap(),
                )?
            }
        }
    }
    Ok(out)
}
fn covariance(r: &Receiver, ports: &[f64], src: &[Noise], freq: f64) -> Result<Vec<f64>> {
    let s = &r.solver;
    let n = s.state().len();
    let h = ports.len() / n;
    let z = s.harmonic(freq, ports, true)?;
    let mut a = vec![vec![0.; src.len()]; h];
    let mut b = a.clone();
    let mut largest = 0f64;
    for (i, chunk) in z.chunks_exact(2 * n).enumerate() {
        for (j, y) in src.iter().enumerate() {
            let g = y.level(freq);
            a[i][j] = dot(&chunk[..n], y.dir) * g;
            b[i][j] = dot(&chunk[n..], y.dir) * g
        }
        largest = largest.max(dot(&a[i], &a[i]) + dot(&b[i], &b[i]));
    }
    let mut l = vec![0.; 2 * h * h];
    for i in 0..h {
        for j in 0..=i {
            let mut x = dot(&a[i], &a[j]) + dot(&b[i], &b[j]);
            let mut y = dot(&b[i], &a[j]) - dot(&a[i], &b[j]);
            for k in 0..j {
                let p = 2 * (i * h + k);
                let q = 2 * (j * h + k);
                x -= l[p] * l[q] + l[p + 1] * l[q + 1];
                y -= l[p + 1] * l[q] - l[p] * l[q + 1]
            }
            let p = 2 * (i * h + j);
            if i == j {
                l[p] = (x + 1e-34 + largest * 1e-14).sqrt();
                if !l[p].is_finite() {
                    return Err("nonpositive spectral covariance".into());
                }
            } else {
                let v = l[2 * j * (h + 1)];
                l[p] = x / v;
                l[p + 1] = y / v
            }
        }
    }
    Ok(l)
}
fn noise_bank(r: &Receiver, ports: &[f64], len: usize) -> Result<(Vec<f32>, Vec<i32>)> {
    let h = ports.len() / r.solver.state().len();
    let short = len < 16384;
    let count = if short { 12 } else { 48 };
    let src = r.noise();
    let mut grid = vec![1, 299999, 300000, 3000000, 3000001, 4000000];
    let fc = if r.solver.equations().drives.contains_key("I.mix") {
        455000
    } else {
        990000
    };
    let span = if short { 36000 } else { 50000 };
    grid.extend((250..4000000).step_by(if short { 20000 } else { 5000 }));
    grid.extend((fc - span..=fc + span).step_by(if short { 500 } else { 250 }));
    grid.extend((945000..=1035000).step_by(500));
    grid.sort_unstable();
    grid.dedup();
    let size = 4 * SPAN;
    let fft = Transform::new(size);
    let mut weights = Vec::with_capacity(16001);
    weights.push(vec![]);
    let mut j = 1;
    let mut left = covariance(r, ports, &src, grid[0] as f64)?;
    let mut right = covariance(r, ports, &src, grid[1] as f64)?;
    for k in 1..=16000 {
        let f = k * 250;
        while grid[j] < f {
            j += 1;
            left = right;
            right = covariance(r, ports, &src, grid[j] as f64)?
        }
        let t = (f - grid[j - 1]) as f64 / (grid[j] - grid[j - 1]) as f64;
        weights.push(
            left.iter()
                .zip(&right)
                .map(|(x, y)| ((1. - t) * x + t * y) * 250f64.sqrt() / 2.)
                .collect::<Vec<_>>(),
        )
    }
    let mut rng = Random(98729);
    let mut output = vec![0.; count * size * h];
    let mut re = vec![vec![0.; size]; h];
    let mut im = re.clone();
    let mut a = vec![0.; h];
    let mut b = a.clone();
    let mut out = vec![0.; size];
    let mut temp = out.clone();
    let window: Vec<_> = (0..size)
        .map(|j| (PI * j as f64 / size as f64).sin())
        .collect();
    for p in 0..count {
        for (k, l) in weights.iter().enumerate().skip(1) {
            for i in 0..h {
                let radius = (-2. * rng.next().ln()).sqrt();
                let (sn, cs) = (TAU * rng.next()).sin_cos();
                a[i] = radius * cs;
                b[i] = radius * sn;
                let (mut x, mut y) = (0., 0.);
                for j in 0..=i {
                    let u = 2 * (i * h + j);
                    x += l[u] * a[j] - l[u + 1] * b[j];
                    y += l[u] * b[j] + l[u + 1] * a[j]
                }
                re[i][k] = x;
                re[i][size - k] = x;
                im[i][k] = y;
                im[i][size - k] = -y;
            }
        }
        for i in 0..h {
            fft.apply(&re[i], &im[i], &mut out, &mut temp, 1);
            for j in 0..size {
                output[(p * size + j) * h + i] = (out[j] * window[j]) as f32
            }
        }
    }
    let pick = (0..(len + 352) / 32 + 3)
        .map(|_| (rng.next() * count as f64) as i32)
        .collect();
    Ok((output, pick))
}
impl Receiver {
    pub fn sound(&self, len: usize) -> Result<Vec<f32>> {
        if self.fixture.terminals.get("phone").is_none() {
            return Err("no headphones connected".into());
        }
        if !len.is_power_of_two() || !(512..=131072).contains(&len) {
            return Err("invalid programme duration".into());
        }
        let s = &self.solver;
        let w = self.stream()?;
        let mut ports = w.u.clone();
        let d = &self.fixture.terminals["detector"];
        for (a, b) in [
            (text(d, "output"), text(d, "ground")),
            (
                self.fixture.terminals["scope"]["tips"][self.fixture.tap]
                    .as_str()
                    .unwrap(),
                "guard",
            ),
            ("bnc", "guard"),
            ("phones", "G61"),
            ("HP", "0"),
            ("HP/kPa", "0"),
        ] {
            ports.extend(row(s, a, b))
        }
        let fb = s.feedback(&w, &ports, FS)?;
        let stations = Station::all(&self.fixture);
        let (env, osc) = modulate(self, &ports, &stations, len)?;
        let spur = tones(self, &ports)?;
        let (noise, pick) = noise_bank(self, &ports, len)?;
        let lo: Vec<_> = (0..SPAN).map(|i| self.clock(i as f64 / FS)).collect();
        let step = 1.5 * FS;
        let trace = listen(
            &[
                len as u32,
                UP as u32,
                stations.len() as u32,
                (fb.decay.len() / 2) as u32,
                w.m as u32,
            ],
            &env,
            &osc,
            &spur,
            &noise,
            &pick,
            &w,
            step,
            &fb.z,
            &fb.decay,
            &fb.inject,
            &fb.observe,
            &lo,
        )?;
        let taps: Vec<_> = (0..193)
            .map(|i| {
                let x = TAU * i as f64 / 192.;
                sinc((i as f64 - 96.) * 13600. / 64000.)
                    * (0.42 - 0.5 * x.cos() + 0.08 * (2. * x).cos())
            })
            .collect();
        let total = taps.iter().sum::<f64>();
        let channel = |ch| {
            let start = ch * 4 * (len + 352) + 320 * 4 - 96;
            (0..len).map(move |i| start + i * 4)
        };
        for j in channel(0usize) {
            if (dot(&trace[j..j + 193], &taps) / total).abs() > 2.4 {
                return Err("headphone overload".into());
            }
        }
        Ok(channel(2)
            .map(|j| (1000. * dot(&trace[j..j + 193], &taps) / total) as f32)
            .collect())
    }
}
