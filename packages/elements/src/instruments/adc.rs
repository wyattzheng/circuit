//! Pipelined converter with sample capacitor, reference recharge and BNC return.
use super::storage::Storage;
use circuit_core::Result;
use std::f64::consts::{PI, SQRT_2, TAU};
pub struct Stage {
    pub threshold: f64,
    pub trim: f64,
    pub gain: f64,
    pub limit: f64,
    pub register: f64,
}
pub struct Adc {
    pub bandwidth: f64,
    pub density: f64,
    pub driver: f64,
    pub reverse: f64,
    pub cap: f64,
    pub switch: f64,
    pub leak: f64,
    pub feed: f64,
    pub temp: f64,
    pub nominal: f64,
    pub impedance: f64,
    pub bypass: f64,
    pub line_gain: f64,
    pub logic: f64,
    pub jitter: f64,
    pub duty: f64,
    pub clock_cap: f64,
    pub bit_cap: f64,
    pub dac_cap: f64,
    pub offset: f64,
    pub trim: f64,
    pub settle: f64,
    pub stages: Vec<Stage>,
}
#[derive(Clone, Default)]
pub struct History {
    filter: [f64; 4],
    h: f64,
    reference: f64,
    last: u32,
    driver: f64,
    jitter: f64,
    word: Vec<u32>,
    pipeline: Vec<f64>,
}
pub struct Record {
    pub codes: Vec<i16>,
    pub power: Vec<f64>,
    pub kick: Vec<f64>,
    pub next: History,
}
fn gaussian(mut seed: u32) -> impl FnMut() -> f64 {
    let mut rand = move || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed as f64 + 0.5) / 4294967296.
    };
    move || (-2. * rand().ln()).sqrt() * (TAU * rand()).cos()
}
fn filter(x: &mut [f64], k: f64, prior: Option<[f64; 4]>) -> [f64; 4] {
    let a = 1. / (1. + SQRT_2 * k + k * k);
    let (b, c, d) = (
        k * k * a,
        2. * (k * k - 1.) * a,
        (1. - SQRT_2 * k + k * k) * a,
    );
    let [mut x1, mut x2, mut y1, mut y2] = prior.unwrap_or([x[0]; 4]);
    for v in x {
        let y = b * (*v + 2. * x1 + x2) - c * y1 - d * y2;
        x2 = x1;
        x1 = *v;
        y2 = y1;
        y1 = y;
        *v = y
    }
    [x1, x2, y1, y2]
}
impl Adc {
    pub fn convert(
        &self,
        raw: &[f64],
        rail: &[f64],
        fs: f64,
        div: f64,
        bits: usize,
        seq: u32,
        prev: Option<&History>,
    ) -> Result<Record> {
        let n = raw.len();
        if !matches!(bits, 8 | 10 | 12)
            || bits > self.stages.len()
            || n == 0
            || rail.len() != n
            || !(div > 0. && fs > 2. * self.bandwidth)
            || prev.is_some_and(|x| x.word.len() != bits)
        {
            return Err("invalid acquisition".into());
        }
        let dt = 1. / fs;
        let half = 1 << (bits - 1);
        let gain = self.nominal / (4. * div);
        let mut signal: Vec<_> = raw.iter().map(|&v| v as f32 as f64).collect();
        let mean = signal.iter().sum::<f64>() / n as f64;
        for x in &mut signal {
            *x -= mean
        }
        let k = (PI * self.bandwidth / fs).tan();
        let state = filter(&mut signal, k, prev.map(|s| s.filter));
        let mut source = gaussian(1276183u32.wrapping_add(seq.wrapping_mul(2654435761)));
        let mut noise: Vec<_> = (0..n + 128).map(|_| source()).collect();
        filter(&mut noise, k, None);
        let rms = self.density * (self.bandwidth * PI / 8f64.sqrt()).sqrt();
        let scale = rms / (noise[128..].iter().map(|x| x * x).sum::<f64>() / n as f64).sqrt();
        for (x, y) in signal.iter_mut().zip(&noise[128..]) {
            *x += scale * y
        }
        let salt = seq.wrapping_mul(2246822519);
        let (mut phase, mut thermal) = (gaussian(613 ^ salt), gaussian(935 ^ salt));
        let cell = Storage {
            c: self.cap,
            on: self.switch + self.driver,
            off: self.leak,
        };
        let sigma = (1.380649e-23 * self.temp / self.cap).sqrt();
        let mut s = prev.cloned().unwrap_or_else(|| History {
            reference: self.nominal,
            word: vec![0; bits],
            pipeline: vec![0.; bits],
            ..Default::default()
        });
        s.filter = state;
        let mut record = Record {
            codes: vec![0; n],
            power: vec![0.; n],
            kick: vec![0.; n],
            next: History::default(),
        };
        for i in 0..n + bits {
            let j = phase() * self.jitter;
            let t = dt + j - s.jitter;
            s.jitter = j;
            let target = self.nominal + self.line_gain * (rail[i.min(n - 1)] as f32 as f64);
            let replenish =
                (target - s.reference) * -(-t / (self.impedance * self.bypass)).exp_m1();
            s.reference += replenish;
            let mut supply = self.clock_cap * self.logic + self.bypass * replenish.max(0.);
            if i < n {
                let a = (-t * self.duty / (cell.on * cell.c)).exp();
                let adj = if j < 0. {
                    i.saturating_sub(1)
                } else {
                    (i + 1).min(n - 1)
                };
                let vin = signal[i] + j.abs() / dt * (signal[adj] - signal[i]);
                let src = (vin * gain).clamp(-1.25 * self.nominal, 1.25 * self.nominal);
                s.h *= cell.hold(t * (1. - self.duty));
                let charge =
                    self.cap * ((src - s.h) * (1. - a) + sigma * (1. - a * a).sqrt() * thermal());
                s.h += charge / self.cap - self.feed * self.logic / self.cap;
                let driver = src - self.driver * charge / t;
                if i != 0 || prev.is_some() {
                    record.kick[i] = -self.reverse * (driver - s.driver) / dt
                }
                s.driver = driver;
                supply += charge.max(0.);
            }
            if i >= bits || prev.is_some() {
                let out = s.word[bits - 1];
                if i >= bits {
                    record.codes[i - bits] = out as i16 - half as i16
                }
                supply += (out ^ s.last).count_ones() as f64 * self.bit_cap * self.logic;
                s.last = out;
            }
            let mut demand = 0.;
            for k in (0..bits).rev() {
                if (prev.is_none() && k > i) || i >= n + k {
                    continue;
                }
                let stage = &self.stages[k];
                let v = if k == 0 {
                    s.h + self.offset + s.reference * 0.5 / half as f64
                } else {
                    s.pipeline[k - 1]
                };
                let bit = v >= stage.threshold;
                let trim = if k % 2 == 0 { self.trim } else { -self.trim };
                let level = if bit { 1. } else { -1. } * s.reference * (1. + trim + stage.trim);
                let residual =
                    ((stage.gain * v - level) * self.settle).clamp(-stage.limit, stage.limit);
                s.word[k] = if k == 0 { 0 } else { 2 * s.word[k - 1] } + bit as u32;
                s.pipeline[k] = residual * stage.register;
                demand +=
                    self.dac_cap * s.reference * (0.5 + 0.5 * (v / s.reference).abs().min(1.))
                        / (1 << k) as f64;
            }
            s.reference -= demand / self.bypass;
            if i < n {
                record.power[i] = supply / dt
            }
            if i + 1 == n {
                record.next = s.clone()
            }
        }
        Ok(record)
    }
}
