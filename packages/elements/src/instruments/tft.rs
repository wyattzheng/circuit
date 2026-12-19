use super::{Backlight, Light, storage::Storage};
use circuit_core::{ClockedElement, DisplayState, Element, Pixels, Result, Stamp, Surface, Var};
use std::{any::Any, f64::consts::PI};

#[derive(Clone, Copy)]
pub struct PanelSettings {
    pub hz: f64,
    pub pf: f64,
    pub leak_tohm: f64,
    pub response_ms: f64,
    pub duty: f64,
    pub vdd: f64,
    pub on_kohm: f64,
    pub lamp_v: f64,
    pub lamp: Backlight,
}
impl Default for PanelSettings {
    fn default() -> Self {
        Self {
            hz: 60.,
            pf: 0.6,
            leak_tohm: 1.,
            response_ms: 12.,
            duty: 1.,
            vdd: 4.99325,
            on_kohm: 450.,
            lamp_v: 4.99325,
            lamp: Backlight::default(),
        }
    }
}
impl PanelSettings {
    fn validate(&self) -> Result<()> {
        if ![
            self.hz,
            self.pf,
            self.leak_tohm,
            self.response_ms,
            self.on_kohm,
            self.lamp.current,
        ]
        .iter()
        .all(|x| x.is_finite() && *x > 0.)
            || ![
                self.vdd,
                self.lamp_v,
                self.lamp.vf,
                self.lamp.slope,
                self.lamp.knee,
            ]
            .iter()
            .all(|x| x.is_finite() && *x >= 0.)
            || !(0.0..=1.).contains(&self.duty)
        {
            return Err("invalid panel parameters".into());
        }
        Ok(())
    }
}

/// RGB565 latch, row selection and lamp controls use the existing five-terminal bus.
/// The row driver and backlight own their supply stamps.
pub struct Tft {
    pub surface: Surface,
}
impl Element for Tft {
    fn ports(&self) -> usize {
        5
    }
    fn stamp(&self, _: &str, _: &[Var], _: &mut dyn Stamp) -> Result<()> {
        Ok(())
    }
    fn features(&self) -> Vec<&dyn Any> {
        vec![&self.surface]
    }
}

pub enum Scan {
    Warm(u32),
    Frame,
    Elapsed(f64),
}
pub struct PanelDrive<'a> {
    pub words: &'a [u16],
    pub settings: PanelSettings,
    pub scan: Scan,
}

#[derive(Clone)]
pub struct PanelState {
    surface: Surface,
    pub rgba: Vec<u8>,
    pub voltage: Vec<f32>,
    pub transmission: Vec<f32>,
    pub row_pc: Vec<f64>,
    pub drive: Vec<f64>,
    pub line: usize,
    pub phase: f64,
    pub frames: u32,
    pub light: Light,
    pub mean_ua: f64,
    pub hold: f64,
}
impl DisplayState for PanelState {
    fn pixels(&self) -> Pixels<'_> {
        Pixels {
            surface: self.surface,
            rgba: &self.rgba,
        }
    }
}
impl PanelState {
    pub fn new(surface: Surface) -> Result<Self> {
        let Surface {
            width: w,
            height: h,
        } = surface;
        let n = w
            .checked_mul(h)
            .filter(|n| (1..=4_194_304).contains(n))
            .ok_or("invalid surface")?;
        Ok(Self {
            surface,
            rgba: vec![255; n * 4],
            voltage: vec![0.; 3 * n],
            transmission: vec![0.; 3 * n],
            row_pc: vec![0.; h],
            drive: vec![0.; w * 3],
            line: 0,
            phase: 0.,
            frames: 0,
            light: Light::default(),
            mean_ua: 0.,
            hold: 0.,
        })
    }
}

struct Timing {
    cell: Storage,
    settings: PanelSettings,
    dt: f64,
    row: f64,
    on: f64,
    factor: f64,
    // 32 red/blue and 64 green possible column levels.
    levels: [f64; 96],
}
impl Timing {
    fn new(p: PanelSettings, h: usize) -> Self {
        let cell = Storage {
            c: p.pf * 1e-12,
            on: p.on_kohm * 1e3,
            off: p.leak_tohm * 1e12,
        };
        let dt = 1. / p.hz;
        let row = dt / h as f64;
        let on = row * 0.84;
        let hold = cell.hold(dt - on);
        let factor = ((1. - hold * hold) * cell.off * cell.c / (2. * (dt - on))).sqrt();
        let levels = std::array::from_fn(|i| {
            let code = if i < 32 {
                i as f64 / 31.
            } else {
                (i - 32) as f64 / 63.
            };
            p.vdd * (0.18 + 0.68 * 2. / PI * code.powf(1.1).asin())
        });
        Self {
            cell,
            settings: p,
            dt,
            row,
            on,
            factor,
            levels,
        }
    }
    fn optical(v: f64) -> f64 {
        (0.5 * PI * ((v.abs() - 0.9) / 3.4).clamp(0., 1.))
            .sin()
            .powi(2)
    }
    fn slew(&self, a: f64, b: f64, t: f64) -> f64 {
        let tau = self.settings.response_ms * 0.001 * if b > a { 1. } else { 1.45 };
        b + (a - b) * (-t / tau).exp()
    }
    fn evolve(&self, s: &mut PanelState, j: usize, dt: f64) {
        s.transmission[j] = self.slew(
            s.transmission[j] as f64,
            Self::optical(s.voltage[j] as f64),
            dt,
        ) as f32;
    }
    fn index(word: u16, ch: usize) -> usize {
        let v = word as usize;
        match ch % 3 {
            0 => v >> 11,
            1 => 32 + ((v >> 5) & 63),
            _ => v & 31,
        }
    }
    fn sign(frames: u32) -> f64 {
        if frames.is_multiple_of(2) { 1. } else { -1. }
    }
    fn channel(&self, light: f64, t: f64) -> u8 {
        (255. * (light * (0.00045 + 0.99955 * t)).max(0.).powf(1. / 2.2)).round() as u8
    }

    /// A VSYNC checkpoint or one complete subsequent frame.
    fn frame(&self, s: &mut PanelState, words: &[u16], warm: Option<u32>) {
        let Surface {
            width: w,
            height: h,
        } = s.surface;
        let (keep, gain) = self.cell.track(self.on);
        let hold = self.cell.hold(self.dt - self.on);
        let warmup = warm.map(|frames| {
            self.levels.map(|drive| {
                let (mut pre, mut opt) = (0., 0.);
                for i in 0..frames - 1 {
                    let v = pre * keep + Self::sign(i) * drive * gain;
                    opt = self.slew(opt, Self::optical(v * self.factor), self.dt);
                    pre = v * hold;
                }
                (pre, opt)
            })
        });
        s.row_pc.fill(0.);
        let phase = Self::sign(warm.map(|n| n - 1).unwrap_or(s.frames));
        for y in 0..h {
            let age = (h - 1 - y) as f64 * self.row + (self.row - self.on);
            for j in y * w * 3..(y + 1) * w * 3 {
                let index = Self::index(words[j / 3], j);
                let (pre, before) = if let Some(lut) = &warmup {
                    lut[index]
                } else {
                    let old = s.voltage[j] as f64;
                    let v = old * self.cell.hold(y as f64 * self.row);
                    // Recover the voltage at the preceding gate close from the aged checkpoint.
                    let opt = self.slew(
                        s.transmission[j] as f64,
                        Self::optical(old * self.cell.hold(-age) * self.factor),
                        y as f64 * self.row,
                    );
                    (v, opt)
                };
                let post = keep * pre + phase * self.levels[index] * gain;
                let t = self.slew(before, Self::optical(post * self.factor), age + self.on);
                s.voltage[j] = (post * self.cell.hold(age)) as f32;
                s.transmission[j] = t as f32;
                s.row_pc[y] += self.settings.pf * (post - pre).abs();
                s.rgba[4 * (j / 3) + j % 3] = self.channel(s.light.relative, t);
            }
        }
        s.frames = warm.unwrap_or(s.frames + 1);
        s.hold = hold;
        s.phase = 0.;
        s.line = 0;
    }

    /// A row already selected retains its previous column latch, even across host calls.
    fn elapsed(&self, s: &mut PanelState, words: &[u16], seconds: f64) {
        let Surface {
            width: w,
            height: h,
        } = s.surface;
        let mut touched = vec![false; h];
        let mut t = 0.;
        let row = 1. / (h as f64 * self.settings.hz);
        let on = row * 0.84;
        while t < seconds - 1e-15 {
            let y = s.line;
            let base = y * w * 3;
            if !touched[y] {
                touched[y] = true;
                if t > 0. {
                    self.idle(s, base, w, t);
                }
            }
            if s.phase == 0. {
                let (keep, gain) = self.cell.track(on);
                s.row_pc[y] = 0.;
                for j in 0..w * 3 {
                    let level = self.levels[Self::index(words[y * w + j / 3], j)];
                    s.drive[j] = Self::sign(s.frames) * level;
                    s.row_pc[y] += self.settings.pf
                        * ((keep - 1.) * s.voltage[base + j] as f64 + gain * s.drive[j]).abs();
                }
            }
            let charging = s.phase < on;
            let stop = if charging { on } else { row };
            let dt = (seconds - t).min(stop - s.phase);
            let (keep, gain) = if charging {
                self.cell.track(dt)
            } else {
                (self.cell.hold(dt), 0.)
            };
            for j in 0..w * 3 {
                let k = base + j;
                s.voltage[k] = (s.voltage[k] as f64 * keep + gain * s.drive[j]) as f32;
                self.evolve(s, k, dt);
            }
            t += dt;
            s.phase += dt;
            if s.phase >= stop - 1e-15 {
                if charging {
                    s.phase = on;
                } else {
                    if seconds > t {
                        self.idle(s, base, w, seconds - t);
                    }
                    s.phase = 0.;
                    s.line += 1;
                    if s.line == h {
                        s.frames += 1;
                        s.line = 0;
                    }
                }
            }
        }
        for (y, active) in touched.into_iter().enumerate() {
            if !active {
                self.idle(s, y * w * 3, w, seconds);
            }
        }
        for (j, &t) in s.transmission.iter().enumerate() {
            s.rgba[4 * (j / 3) + j % 3] = self.channel(s.light.relative, t as f64);
        }
    }
    fn idle(&self, s: &mut PanelState, base: usize, width: usize, t: f64) {
        let decay = self.cell.hold(t);
        for k in base..base + width * 3 {
            s.voltage[k] = (s.voltage[k] as f64 * decay) as f32;
            self.evolve(s, k, t);
        }
    }
}

impl ClockedElement for Tft {
    type State = PanelState;
    type Input<'a> = PanelDrive<'a>;
    fn advance(&self, s: &mut PanelState, input: PanelDrive<'_>) -> Result<()> {
        let PanelDrive {
            words,
            settings: p,
            scan,
        } = input;
        p.validate()?;
        let Surface {
            width: w,
            height: h,
        } = self.surface;
        if s.surface != self.surface
            || words.len() != w * h
            || s.line >= h
            || !s.phase.is_finite()
            || s.phase < 0.
            || s.voltage.len() != w * h * 3
            || s.transmission.len() != w * h * 3
            || s.rgba.len() != w * h * 4
            || s.row_pc.len() != h
            || s.drive.len() != w * 3
        {
            return Err("incompatible display state".into());
        }
        match scan {
            Scan::Warm(n) if !(1..=1000).contains(&n) => return Err("invalid warmup".into()),
            Scan::Elapsed(t)
                if !(0.0..0.1).contains(&t) || s.phase > 1. / (h as f64 * p.hz) || p.hz > 1000. =>
            {
                return Err("invalid scan clock".into());
            }
            _ => (),
        }
        let timing = Timing::new(p, h);
        s.light = p.lamp.point(p.lamp_v, p.duty);
        match scan {
            Scan::Warm(n) => timing.frame(s, words, Some(n)),
            Scan::Frame => timing.frame(s, words, None),
            Scan::Elapsed(t) => timing.elapsed(s, words, t),
        }
        s.mean_ua = s.row_pc.iter().sum::<f64>() * 1e-6 * p.hz;
        Ok(())
    }
}
