use crate::{fixture::*, receiver::*};
use circuit_core::Result;
use circuit_solver::{Stream, mul};
use std::f64::consts::{SQRT_2, TAU};
pub const RATE: f64 = 200_000_000.;
pub const BLOCK: usize = 50_000;
pub const ORIGIN: f64 = 43690. / 16000.;
pub struct Random(pub u32);
impl Random {
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let s = self.0;
        let mut t = (s ^ (s >> 15)).wrapping_mul(s | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t));
        ((t ^ (t >> 14)) as f64 + 0.5) / 4294967296.
    }
}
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
pub struct Station {
    pub key: String,
    pub frequency: f64,
    pub emf: f64,
    pub phase: f64,
    pub delay: f64,
    pub depth: f64,
    pcm: &'static [u8],
}
impl Station {
    pub fn all(f: &Fixture) -> Vec<Self> {
        f.parts
            .iter()
            .filter(|p| p["type"] == "Station")
            .map(|item| {
                let p = &item["params"];
                let link = &p["links"][1];
                let delay = num(link, "delayS");
                let frequency = num(p, "frequency");
                let file: &[u8] = match text(p, "programme_file") {
                    "1008.wav" => include_bytes!("../programs/1008.wav"),
                    "1017.wav" => include_bytes!("../programs/1017.wav"),
                    "1179.wav" => include_bytes!("../programs/1179.wav"),
                    "945.wav" => include_bytes!("../programs/945.wav"),
                    "990.wav" => include_bytes!("../programs/990.wav"),
                    "999.wav" => include_bytes!("../programs/999.wav"),
                    _ => unreachable!(),
                };
                Self {
                    key: text(item, "ref").into(),
                    frequency,
                    emf: num(link, "emfV"),
                    phase: num(p, "phase") - TAU * frequency * delay,
                    delay,
                    depth: num(p, "depth"),
                    pcm: &file[44..],
                }
            })
            .collect()
    }
    pub fn sample(&self, z: f64) -> f64 {
        let j = z.floor();
        let u = z - j;
        let get = |k: i64| {
            let t = k.rem_euclid((self.pcm.len() / 2) as i64) as usize * 2;
            i16::from_le_bytes([self.pcm[t], self.pcm[t + 1]]) as f64 / 32768.
        };
        1. + self.depth * ((1. - u) * get(j as i64) + u * get(j as i64 + 1))
    }
}
pub struct Noise<'a> {
    pub key: String,
    pub dir: &'a [f64],
    pub density: f64,
    pub sky: bool,
}
impl Noise<'_> {
    pub fn level(&self, f: f64) -> f64 {
        if !self.sky {
            self.density
        } else if (3e5..=3e6).contains(&f) {
            self.density * (f / 990000.).powf(0.615)
        } else {
            0.
        }
    }
}
impl Receiver {
    pub fn stream(&self) -> Result<Stream> {
        let s = &self.solver;
        s.stream(
            RATE,
            CARRIER,
            s.equations().drives.get("I.mix").map(|v| {
                (
                    row(s, "s", "sg"),
                    v.clone(),
                    std::rc::Rc::new(circuit_elements::radio::Mixer {
                        thermal: num(self.fixture.get("I.mix"), "vt"),
                    }) as std::rc::Rc<dyn circuit_core::PortLaw>,
                )
            }),
        )
    }
    pub fn noise(&self) -> Vec<Noise<'_>> {
        let mut a = vec![];
        let mut counts = std::collections::BTreeMap::new();
        let eq = self.solver.equations();
        for p in &self.fixture.parts {
            let density = num(&p["params"], "density");
            if density > 0. && matches!(text(p, "type"), "Spectrum" | "SkyNoise") {
                let key = text(p, "ref");
                a.push(Noise {
                    key: key.into(),
                    dir: &eq.drives[key],
                    density,
                    sky: p["type"] == "SkyNoise",
                })
            }
        }
        for (key, dir) in &eq.noise {
            let i = counts.entry(key).or_insert(0);
            a.push(Noise {
                key: format!("{key}#{i}"),
                dir,
                density: 1.,
                sky: false,
            });
            *i += 1
        }
        a
    }
    pub fn clock(&self, t: f64) -> f64 {
        if !self.solver.equations().drives.contains_key("I.mix") {
            return 0.;
        }
        let p = self.fixture.get("LO");
        2. * num(self.fixture.get("I.mix"), "gain")
            * num(p, "peak")
            * (TAU * num(p, "frequency") * t).cos()
    }
}
pub struct Excitation {
    pub rhs: Vec<f64>,
    pub lo: Vec<f64>,
    pub tail: Vec<f64>,
    pub ramp: Vec<f64>,
}
impl Excitation {
    pub fn new(r: &Receiver, stream: &Stream, seq: usize, prior: &[f64]) -> Result<Self> {
        let len = if seq == 0 { 4 * BLOCK } else { BLOCK };
        let n = stream.n;
        let eq = r.solver.equations();
        let time = |i: usize| ((seq * BLOCK + BLOCK) as f64 - len as f64) / RATE + i as f64 / RATE;
        let clock = |i| time(i) + ORIGIN + 0.020;
        let lo = if eq.drives.contains_key("I.mix") {
            let p = r.fixture.get("LO");
            let gain = 2. * num(r.fixture.get("I.mix"), "gain") * num(p, "peak");
            let w = TAU * num(p, "frequency");
            (0..len).map(|i| gain * (w * clock(i)).cos()).collect()
        } else {
            vec![0.; len]
        };
        let ramp: Vec<_> = (0..len)
            .map(|i| {
                if seq > 0 {
                    1.
                } else {
                    (TAU / 4. * (i as f64 / (RATE * 60e-6)).min(1.))
                        .sin()
                        .powi(2)
                }
            })
            .collect();
        let mut initial = vec![0.; n];
        let mut rhs = vec![0.; n * len];
        let mut send = |dir: &[f64], wave: &dyn Fn(usize) -> f64, fade: bool| {
            let v = mul(&stream.k, dir);
            for (i, chunk) in rhs.chunks_exact_mut(n).enumerate() {
                let x = wave(i) * if fade { ramp[i] } else { 1. };
                for (a, b) in chunk.iter_mut().zip(&v) {
                    *a += x * b
                }
            }
        };
        let stations = Station::all(&r.fixture);
        for item in &r.fixture.parts {
            let key = text(item, "ref");
            let p = &item["params"];
            if item["type"] == "Station" {
                let s = stations.iter().find(|a| a.key == key).unwrap();
                send(
                    &eq.drives[key],
                    &|i| {
                        let t = ORIGIN + time(i);
                        SQRT_2
                            * s.emf
                            * s.sample((t - s.delay) * 16000.)
                            * (TAU * s.frequency * t + s.phase).cos()
                    },
                    true,
                )
            }
            if item["type"] != "Spectrum" {
                continue;
            }
            let dir = &eq.drives[key];
            let hz = num(p, "frequency");
            let rms = num(p, "rms");
            if hz * rms != 0. {
                let w = num(p, "edge_ns") * 1e-9 * hz;
                let x = TAU / 2. * w;
                let scale = TAU * SQRT_2 / 8. * rms * x / x.sin();
                send(
                    dir,
                    &|i| {
                        scale
                            * ((0.25 - ((clock(i) * hz + 0.5) % 1. - 0.5).abs()) * 2. / w)
                                .clamp(-1., 1.)
                    },
                    true,
                )
            }
            for line in p["lines"].as_array().unwrap() {
                let [hz, rms, phase] = std::array::from_fn(|i| line[i].as_f64().unwrap());
                if rms == 0. {
                    continue;
                }
                let phi = |i| TAU * hz * clock(i) + phase;
                if seq == 0 && hz < 1000. {
                    let ac = r.solver.harmonic(hz, dir, false)?;
                    let (s, c) = phi(0).sin_cos();
                    for j in 0..n {
                        initial[j] += SQRT_2 * rms * c * ac[j];
                        initial[j] -= SQRT_2 * rms * s * ac[n + j]
                    }
                }
                send(dir, &|i| SQRT_2 * rms * phi(i).cos(), hz >= 1000.)
            }
        }
        let fft = Transform::new(len);
        let df = RATE / len as f64;
        let mut re = vec![0.; len];
        let mut im = re.clone();
        let mut a = re.clone();
        let mut b = re.clone();
        for pair in r.noise().chunks(2) {
            re.fill(0.);
            im.fill(0.);
            for (ch, src) in pair.iter().enumerate() {
                let mut rng = Random(
                    src.key
                        .encode_utf16()
                        .fold((9001 + seq * 1000003) as u32, |s, c| {
                            (s ^ c as u32).wrapping_mul(16777619)
                        }),
                );
                for i in 1..=len / 4 {
                    let radius =
                        (-2. * rng.next().ln() * df).sqrt() / 2. * src.level(i as f64 * df);
                    let (s, c) = (TAU * rng.next()).sin_cos();
                    let (x, y) = (radius * c, radius * s);
                    if ch == 0 {
                        re[i] = x;
                        re[len - i] = x;
                        im[i] = y;
                        im[len - i] = -y
                    } else {
                        re[i] -= y;
                        re[len - i] += y;
                        im[i] += x;
                        im[len - i] += x
                    }
                }
            }
            fft.apply(&re, &im, &mut a, &mut b, 1);
            for (src, values) in pair.iter().zip([&a, &b]) {
                send(src.dir, &|i| values[i], true)
            }
        }
        let tail = rhs[rhs.len() - n..].to_vec();
        for j in (n..rhs.len()).rev() {
            rhs[j] += rhs[j - n]
        }
        if seq > 0 {
            for j in 0..n {
                rhs[j] += prior[j]
            }
        } else {
            let correction = mul(&stream.k, &mul(&eq.a, &initial));
            for j in 0..n {
                rhs[n + j] += initial[j] - 2. * correction[j]
            }
        }
        Ok(Self {
            rhs,
            tail,
            ramp,
            lo,
        })
    }
}
