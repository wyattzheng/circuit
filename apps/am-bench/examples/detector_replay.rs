//! Replay measured Q2.C voltage through the bench detector, separately per frame.
//! cargo run -q -r -p am-bench --example detector_replay -- 6250000 [linear]
//! stdin/stdout are little-endian f64 volts. Input is the loaded terminal voltage,
//! not an unloaded generator. Discard the initial settling transient in analysis.
#[path = "../calibration/s9018/detector/audit.rs"]
mod audit;
#[path = "../calibration/s9018/detector/channels.rs"]
mod channels;
use circuit_core::{Circuit, Result, Var};
use circuit_elements::{Capacitor, Resistor, VoltageSource};
use circuit_solver::{Solver, mul};
use std::io::{Read, Write};

fn detector(linear: bool, output_probe: bool) -> Result<Circuit> {
    let mut c = Circuit::new();
    c.add("Q2C", VoltageSource(0.), ["collector", "0"])?;
    c.add(
        "detector",
        am_bench::detector::detector(linear)?.into_element(am_bench::detector::PINS)?,
        ["collector", "out", "0"],
    )?;
    if output_probe {
        // Approximate the 10x probe at the output.
        c.add("probe_r", Resistor(10e6), ["out", "0"])?;
        c.add("probe_c", Capacitor(12e-12), ["out", "0"])?;
    }
    Ok(c)
}
fn replay(fs: f64, samples: &[f64], linear: bool) -> Result<Vec<f64>> {
    replay_with_load(fs, samples, linear, true)
}
fn replay_with_load(
    fs: f64,
    samples: &[f64],
    linear: bool,
    output_probe: bool,
) -> Result<Vec<f64>> {
    if !(fs.is_finite() && fs > 0.) || samples.is_empty() || !samples.iter().all(|x| x.is_finite())
    {
        return Err("invalid sample rate or voltage".into());
    }
    let circuit = detector(linear, output_probe)?;
    let solver = Solver::compile(&circuit)?;
    // Use the low-frequency limit of the trapezoid step, without assuming any RF frequency.
    let stream = solver.stream(fs, fs * 1e-9, None)?;
    let drive = mul(&stream.k, &solver.equations().drives["Q2C"]);
    let mut observe = vec![0.; stream.n];
    observe[solver.equations().index[&Var::voltage("out")]] = 1.;
    let mut history = Vec::new();
    let mut output = Vec::with_capacity(samples.len());
    for (block, chunk) in samples.chunks(8192).enumerate() {
        let n = chunk.len();
        let mut data = stream.run(
            &vec![0.; n * stream.n],
            &vec![0.; n],
            n,
            &observe,
            &history,
            |j, _, rhs| {
                let i = 8192 * block + j;
                // Match the initial source to the DC state. The input capacitor blocks the constant offset.
                let v = (samples[i - 1] - samples[0]) + (samples[i] - samples[0]);
                for (r, d) in rhs.iter_mut().zip(&drive) {
                    *r += d * v;
                }
                Ok(())
            },
        )?;
        history = data.split_off(n);
        output.extend(data);
    }
    Ok(output)
}
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let first = args
        .next()
        .ok_or("expected sample rate, audit, bursts, carrier or stages")?;
    if first == "carrier" {
        if args.len() == 0 {
            return Err("expected physical Q2.C frame paths".into());
        }
        return audit::carrier(args);
    }
    if first == "stages" {
        if args.len() == 0 {
            return Err("expected RF frame paths".into());
        }
        return audit::stages(args);
    }
    if first == "audit" {
        let dir = args
            .next()
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("calibration/s9018/detector")
            });
        return audit::run(&dir);
    }
    if first == "bursts" {
        if args.len() != 0 {
            return Err("pipe supply_bursts into detector_replay bursts".into());
        }
        let mut bytes = Vec::new();
        std::io::stdin()
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        return audit::bursts(&bytes);
    }
    let rate = first.parse::<f64>().map_err(|_| "invalid sample rate")?;
    let linear = match args.next().as_deref() {
        None => false,
        Some("linear") => true,
        _ => return Err("expected [linear]".into()),
    };
    let mut data = Vec::new();
    std::io::stdin()
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() % 8 != 0 {
        return Err("truncated voltage sample".into());
    }
    let input = data
        .chunks_exact(8)
        .map(|x| f64::from_le_bytes(x.try_into().unwrap()))
        .collect::<Vec<_>>();
    let out = replay(rate, &input, linear)?;
    let mut sink = std::io::BufWriter::new(std::io::stdout().lock());
    for v in out {
        sink.write_all(&v.to_le_bytes())
            .map_err(|e| e.to_string())?;
    }
    sink.flush().map_err(|e| e.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn silent_and_am_controls() -> Result<()> {
        let fs = 6.25e6;
        let zeros = vec![0.; 20000];
        assert_eq!(replay(fs, &zeros, false)?, zeros);
        assert_eq!(replay(fs, &vec![0.31; 20000], false)?, zeros);
        let input: Vec<_> = (0..50000)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / fs;
                0.08 * (1. + 0.35 * (a * 1000.).cos()) * (a * 625000.).sin()
            })
            .collect();
        let level = |x: &[f64]| {
            let v = &x[12500..];
            let z = |phase: f64| {
                v.iter()
                    .enumerate()
                    .map(|(i, y)| y * (std::f64::consts::TAU * i as f64 * 1000. / fs + phase).cos())
                    .sum::<f64>()
            };
            z(0.).hypot(z(std::f64::consts::FRAC_PI_2)) * 2. / v.len() as f64
        };
        let rectified = level(&replay(fs, &input, false)?);
        let reference = level(&replay(fs, &input, true)?);
        assert!(
            rectified > 1e-3 && reference < 1e-6,
            "{rectified}, {reference}"
        );
        Ok(())
    }
}
