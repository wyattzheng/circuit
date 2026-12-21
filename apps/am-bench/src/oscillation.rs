//! Controlled startup experiment. Geometry is fixed across trials, so its
//! electrostatic and magnetic interactions need to be assembled only once.
use crate::{
    fields::Fields,
    fixture::{Configuration, Fixture, num},
    receiver::{Receiver, row},
    signals::Random,
};
use circuit_core::Result;
use circuit_solver::mul;
use serde_json::json;
use std::f64::consts::TAU;

pub struct Bench {
    fixture: Fixture,
    fields: Fields,
    gap_mm: Option<f64>,
}

impl Bench {
    pub fn new() -> Result<Self> {
        let mut fixture = Fixture::load(&Configuration::measured_s9018()?)?;
        let fields = Fields::new(&mut fixture)?;
        Ok(Self {
            fixture,
            fields,
            gap_mm: None,
        })
    }

    /// Additional lumped capacitances in pF. They are wiring hypotheses,
    /// independent of the existing field mesh and of the S9018 noise model.
    pub fn receiver(&self, feedback: f64, secondary: f64, bypass: f64) -> Result<Receiver> {
        let mut f = self.fixture.clone();
        for (id, a, b, pf) in [
            ("C.stray.return", "c2", "b1", feedback),
            ("C.stray.input", "s", "sg", secondary),
            ("CB1", "b1", "e1", bypass),
        ] {
            if !pf.is_finite() || pf < 0. {
                return Err(format!("invalid capacitance {id}"));
            }
            if pf > 0. {
                let kind = if id == "CB1" {
                    "Capacitor"
                } else {
                    "ParasiticCapacitor"
                };
                f.parts.push(json!({"ref": id, "type":kind, "pins":[a,b],
                                     "params":{"farad": pf*1e-12}}));
            }
        }
        let cv = num(f.get("CV"), "farad");
        Receiver::from_fields(f, Some(cv), &self.fields)
    }
}

/// Start at the DC operating point, with only S9018 shot noise active.
/// No antenna drive, clocks, switched ripple or fitted AC source. Keep
/// all passive paths, bias, probe loading and nonlinear port laws.
pub fn startup(
    r: &Receiver,
    rate: f64,
    steps: usize,
    noise_steps: usize,
    seed: u32,
) -> Result<Vec<f64>> {
    startup_selected(
        r,
        rate,
        steps,
        noise_steps,
        seed,
        None,
        r.fixture.probe_node(),
    )
}

pub(crate) fn startup_selected(
    r: &Receiver,
    rate: f64,
    steps: usize,
    noise_steps: usize,
    seed: u32,
    source: Option<&str>,
    observed: &str,
) -> Result<Vec<f64>> {
    if steps < 2 || noise_steps >= steps || !(rate.is_finite() && rate > 0.) {
        return Err("invalid startup window".into());
    }
    let s = &r.solver;
    let w = s.stream(rate, crate::receiver::CARRIER, None)?;
    let shot: Vec<_> = s
        .equations()
        .noise
        .iter()
        .filter(|(id, _)| source.is_none_or(|name| id == name))
        .filter(|(id, _)| {
            r.fixture
                .parts
                .iter()
                .any(|p| p["ref"] == id.as_str() && p["type"] == "S9018")
        })
        .map(|(_, dir)| mul(&w.k, dir))
        .collect();
    if shot.is_empty() {
        return Err("no bipolar noise sources".into());
    }
    let mut rng = Random(seed);
    let mut previous = vec![0.; shot.len()];
    let obs = row(s, observed, "guard");
    let mut trace = Vec::with_capacity(steps);
    let mut history = vec![];
    let chunk = steps.min(4096);
    let zeros = vec![0.; chunk * w.n];
    while trace.len() < steps {
        let offset = trace.len();
        let len = (steps - offset).min(chunk);
        let mut data = w.run(
            &zeros[..len * w.n],
            &zeros[..len],
            len,
            &obs,
            &history,
            |i, _, rhs| {
                let t = offset + i;
                if t > noise_steps + 1 {
                    return Ok(());
                }
                for (pair, last) in shot.chunks(2).zip(previous.chunks_mut(2)) {
                    // Box–Muller pair. Each source vector already carries sqrt(2qI).
                    // One-sided PSD integrated up to fs/2 gives variance fs/2.
                    let amp = if t <= noise_steps {
                        (-rate * rng.next().ln()).sqrt()
                    } else {
                        0.
                    };
                    let (sn, cs) = (TAU * rng.next()).sin_cos();
                    for ((v, prior), z) in pair.iter().zip(last).zip([amp * sn, amp * cs]) {
                        let sum = z + *prior; // left + right endpoints of the trapezoid
                        for (x, y) in rhs.iter_mut().zip(v) {
                            *x += sum * y;
                        }
                        *prior = z;
                    }
                }
                Ok(())
            },
        )?;
        history = data.split_off(len);
        trace.extend(data);
    }
    Ok(trace)
}

use crate::{
    capture::Capture,
    signals::{BLOCK, RATE, Transform},
};
use serde_json::Value;

impl Bench {
    /// Observations at Q2.C relative to the probe ground, before ADC quantisation.
    /// The startup and full workbench use the same board and operating point.
    pub fn measure(&self, params: [f64; 3], full: bool) -> Result<Value> {
        let [feedback, secondary, bypass] = params;
        let r = self.receiver(feedback, secondary, bypass)?;
        let s = &r.solver;
        let eq = s.equations();
        let node = |name| eq.index[&crate::receiver::variable(s, name)];
        let coupling_pf = -eq.e[node("b1") * s.state().len() + node("c2")] * 1e12;
        let mut result = if full {
            let mut cap = Capture::from_receiver(r)?;
            let mut y = Vec::with_capacity(2 * BLOCK);
            for _ in 0..2 {
                cap.advance()?;
                y.extend_from_slice(&cap.traces[..BLOCK]);
            }
            observation(&y)
        } else {
            startup_record(&r)?
        };
        result["params"] = json!(params);
        result["gap"] = json!(self.gap_mm);
        result["coupling"] = json!(coupling_pf);
        result["full"] = json!(full);
        Ok(result)
    }
}

/// Observe the installed probe with no station or external RF stimulus.
pub fn startup_record(r: &Receiver) -> Result<Value> {
    startup_from(r, None)
}

/// Restrict the initial shot noise without changing any connected component.
pub fn startup_from(r: &Receiver, source: Option<&str>) -> Result<Value> {
    let grid = crate::signals::Grid::new(&r.fixture)?;
    let trace = startup_selected(
        r,
        grid.rate,
        2 * grid.steps,
        (grid.rate * 25e-6).round() as usize,
        9001,
        source,
        r.fixture.probe_node(),
    )?;
    Ok(analyze_trace(&trace, grid.stride))
}

fn rms(x: &[f64]) -> f64 {
    let mean = x.iter().sum::<f64>() / x.len() as f64;
    (x.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
}

/// Periodic Hann window. Sum one-sided bin powers, correcting the noise
/// bandwidth for integrated volts. Peak search has no expected frequency.
fn observation(trace: &[f64]) -> Value {
    analyze_trace(trace, 1)
}

// Inspect the analogue waveform at the integration clock. Keep the time
// window fixed and retain out-of-band modes instead of aliasing them into it.
pub(crate) fn analyze_trace(trace: &[f64], stride: usize) -> Value {
    let n = 65536 * stride;
    let y = &trace[trace.len() - n..];
    let mean = y.iter().sum::<f64>() / n as f64;
    let re: Vec<_> = y
        .iter()
        .enumerate()
        .map(|(i, x)| (x - mean) * (0.5 - 0.5 * (TAU * i as f64 / n as f64).cos()))
        .collect();
    let mut a = vec![0.; n];
    let mut b = vec![0.; n];
    Transform::new(n).apply(&re, &vec![0.; n], &mut a, &mut b, 1);
    let df = RATE * stride as f64 / n as f64;
    let p: Vec<_> = (0..n / 2)
        .map(|i| 8. * (a[i] * a[i] + b[i] * b[i]) / (n as f64).powi(2))
        .collect();
    let peak = (2..p.len() - 1)
        .max_by(|&j, &k| p[j].total_cmp(&p[k]))
        .unwrap();
    let [l, m, h] = [peak - 1, peak, peak + 1].map(|j| p[j].max(1e-50).ln());
    let delta = if 2. * m > l + h {
        0.5 * (l - h) / (l + h - 2. * m)
    } else {
        0.
    };
    let hz = (peak as f64 + delta.clamp(-0.5, 0.5)) * df;
    let band = |lo: f64, hi: f64| {
        let start = (lo / df).ceil().max(1.) as usize;
        let end = ((hi / df).floor() as usize + 1).min(p.len());
        (p[start..end].iter().sum::<f64>() / 1.5).sqrt()
    };
    let waveform = &y[n - 400 * stride..];
    let bin_max: Vec<_> = p[..(20e6 / df) as usize]
        .chunks(5)
        .map(|chunk| chunk.iter().copied().fold(0., f64::max).sqrt())
        .collect();
    let envelope: Vec<_> = trace.chunks(200 * stride).map(rms).collect();
    json!({"rms":rms(y),"hz":hz,"peak":band(hz-50e3,hz+50e3),"hf":band(2e6,8e6),
        "probe_hf":band(12e6,22e6),"am":band(800e3,930e3),"spectrum":bin_max,"spacing":5.*df,"envelope":envelope,
        "wave":waveform.iter().step_by(stride).map(|v|v-mean).collect::<Vec<_>>()})
}

impl Bench {
    /// Rotate the open end of a collector test wire above the board. The two
    /// stubs are treated as equipotentials. They carry no through current.
    /// All capacitance changes come from a fresh electrostatic field solve.
    pub fn with_gap(gap_mm: f64) -> Result<Self> {
        if !(1.0..=12.).contains(&gap_mm) {
            return Err("invalid wire spacing".into());
        }
        let mut fixture = Fixture::load(&Configuration::measured_s9018()?)?;
        let endpoint = |id: &str| -> Result<[f64; 3]> {
            let point = fixture.get(id)["route"]
                .as_array()
                .and_then(|a| a.last())
                .ok_or("missing lead endpoint")?;
            serde_json::from_value(point.clone()).map_err(|e| e.to_string())
        };
        let base = endpoint("pin.Cin11")?;
        let pivot = endpoint("pin.test.c2")?;
        let top = base[1] + 20.;
        let dx = base[0] - pivot[0];
        let dz = base[2] - pivot[2];
        // Chord of a fixed-radius arc. Only the azimuth changes.
        let angle = 2. * (gap_mm / (2. * dx.hypot(dz))).asin();
        let (s, c) = angle.sin_cos();
        let x = pivot[0] + c * dx - s * dz;
        let z = pivot[2] + s * dx + c * dz;
        for (id, node, route) in [
            ("test.base", "b1", vec![base, [base[0], top, base[2]]]),
            (
                "test.collector",
                "c2",
                vec![
                    pivot,
                    [pivot[0], top, pivot[2]],
                    [x, top, z],
                    [x, base[1], z],
                ],
            ),
        ] {
            fixture
                .parts
                .push(json!({"ref":id,"type":"Geometry","pins":[node],
                "params":{"type":"ConductivePath","kind":"pin","radius":0.30,"route":route}}));
        }
        let fields = Fields::new(&mut fixture)?;
        Ok(Self {
            fixture,
            fields,
            gap_mm: Some(gap_mm),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyzer_preserves_off_bin_voltage() {
        let frequency = 3_123_456.;
        let trace: Vec<_> = (0..2 * BLOCK)
            .map(|i| 3.84 + 0.4 * (TAU * frequency * i as f64 / RATE).sin())
            .collect();
        let data = observation(&trace);
        assert!((data["hz"].as_f64().unwrap() - frequency).abs() < 80.);
        let expected = 0.4 / std::f64::consts::SQRT_2;
        assert!((data["hf"].as_f64().unwrap() - expected).abs() < 1e-6);
    }
}
