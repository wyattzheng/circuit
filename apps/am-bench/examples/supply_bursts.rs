//! Compare the adapter, buck and signal path with no audio clock or programme.
//! The optional pure RF test carrier defaults to zero in the calibration runs.
//! Pipe binary output to the detector_replay example with argument bursts.
#[path = "support/supply_trace.rs"]
mod supply_trace;
use am_bench::{
    detector::loaded_pair_with_adapter,
    receiver::{Receiver, dot, row},
};
use circuit_core::Result;
use serde_json::json;
use std::f64::consts::PI;
use std::io::{self, Write};
use supply_trace::{Run, TUNE};

#[path = "../calibration/s9018/detector/channels.rs"]
mod channels;
use channels::{FIR_SPAN, MS, PROBES, RATE};
const CLOCK: f64 = 249927.3;

// Low pass before exporting the observations. This never enters the solve.
// 16 output periods, Blackman, cutoff 1/4 of the exported sample rate.
fn lowpass(d: usize) -> Vec<f64> {
    let m = (FIR_SPAN / 2) * d;
    let mut taps: Vec<_> = (0..=2 * m)
        .map(|i| {
            let x = PI * (i as f64 - m as f64);
            let a = x / m as f64;
            let b = x / (2. * d as f64);
            let sinc = if i == m { 1. } else { b.sin() / b };
            sinc * (0.42 + 0.5 * a.cos() + 0.08 * (2. * a).cos())
        })
        .collect();
    let sum = taps.iter().sum::<f64>();
    for v in &mut taps {
        *v /= sum;
    }
    taps
}

// Build every control from the same tuned, loaded receiver. A second
// assembly keeps the original dial position, even with the C1 link opened.
fn board(window_mv: f64, connection: &str) -> Result<Receiver> {
    if !(0.0..=100.).contains(&window_mv) {
        return Err("invalid supply hysteresis".into());
    }
    let adapter = connection.starts_with("adapter");
    let r = loaded_pair_with_adapter(CLOCK, TUNE, adapter)?;
    let connection = match connection {
        "adapter" => "normal",
        v => v.strip_prefix("adapter-").unwrap_or(v),
    };

    let current = dot(&row(&r.solver, "DP.shunt", "0"), r.solver.state());
    let mut f = r.fixture;
    let part = |key: &str| {
        f.parts
            .iter()
            .position(|p| p["ref"] == key)
            .ok_or_else(|| format!("missing {key}"))
    };
    let switch = part("DP.bridge")?;
    let positive = part("feed+")?;
    f.parts[switch]["params"]["hysteresis_v"] = json!(window_mv * 1e-3);
    match connection {
        "normal" => {}
        "standby" | "secondary" | "output" if adapter => {
            // Shift only the electrical load of the 10x tip. The measured
            // lead route at the winding is unknown, so keep the geometry.
            let tip = if connection == "output" {
                "bench_output"
            } else {
                "couple1"
            };
            f.terminals["scope"]["probeInput"] = json!(tip);
            for p in &mut f.parts {
                if matches!(
                    p["ref"].as_str(),
                    Some("R.probe" | "C.comp" | "C.tip" | "pin.probe")
                ) {
                    p["pins"][0] = json!(tip);
                }
            }
            if connection == "standby" {
                // Open the positive output switch, keep the shared return,
                // USB input supply, display and controller quiescent load.
                f.parts[positive]["pins"][1] = json!("control/open");
                f.terminals["power"]["standby"] = json!(true);
                f.parts.retain(|p| p["ref"] != "DP.gateLoad");
            }
        }
        "no-cm" if adapter => f.parts.retain(|p| p["ref"] != "PD.Cps"),
        "no-scope-return" if adapter => f.parts.retain(|p| p["ref"] != "PD.Cscope"),
        "open-c1" | "open-c2" => {
            // Interrupt the electrical path. The pin metal remains in place.
            let key = if connection == "open-c1" { "C1" } else { "C2" };
            f.parts.retain(|p| p["ref"] != key);
        }
        "quiet-feed" => {
            // DP100 still switches into the equivalent DC load. Keep common
            // ground and the physical wires; move only the positive feed to
            // a separate 6 V source with four 0.12 ohm cells in series.
            f.parts[positive]["pins"][1] = json!("control/6V");
            f.parts.extend([
                json!({"ref":"control.load","type":"Resistor","pins":["power/out","0"],"params":{"ohm":6./current}}),
                json!({"ref":"control.pack","type":"Inductor","pins":["control/6V","0"],"params":{"henry":0.,"ohm":0.48,"volt":6.}})
            ]);
        }
        _ => return Err(format!("invalid supply control: {connection}")),
    }
    Receiver::assemble(f, Some(r.cv * 1e-12))
}

fn main() -> Result<()> {
    let mut argv = std::env::args().skip(1);
    let args: Vec<f64> = argv
        .by_ref()
        .take(3)
        .map(|v| v.parse().map_err(|_| "invalid number".to_string()))
        .collect::<Result<_>>()?;
    let &[window_mv, mhz, carrier_mv] = args.as_slice() else {
        return Err("expected window mV, integration MHz, Q2 carrier mV RMS".into());
    };
    if ![200., 400., 800.].contains(&mhz) || !(0.0..=500.).contains(&carrier_mv) {
        return Err("invalid integration rate or carrier".into());
    }
    let control = argv.next().unwrap_or_else(|| "adapter".into());
    if argv.next().is_some() {
        return Err("too many arguments".into());
    }
    let r = board(window_mv, &control)?;
    let run = Run {
        fs: mhz * 1e6,
        ms: MS,
        carrier_mv,
        pwm: true,
    };
    let y = run.capture(&r, &PROBES).map_err(|error| {
        if control == "adapter-secondary" && mhz == 200. && error.contains("nonlinear") {
            format!("{error} at 200 MHz with the secondary probe. Repeat at 400 MHz.")
        } else {
            error
        }
    })?;
    let mut last = 0;
    let mut groups = Vec::new();
    for (i, &v) in y[0].iter().enumerate() {
        if v > 5. {
            if i - last > (run.fs * 1e-5) as usize {
                groups.push(i);
            }
            last = i;
        }
    }
    if let (Some(first), Some(end)) = (groups.first(), groups.last())
        && end > first
    {
        eprintln!(
            "{} groups, rate {:.3} Hz",
            groups.len(),
            (groups.len() - 1) as f64 * run.fs / (end - first) as f64
        );
    }
    let d = (run.fs / RATE) as usize;
    let taps = lowpass(d);
    let mut out = io::BufWriter::new(io::stdout().lock());
    for x in y {
        for s in x.windows(taps.len()).step_by(d) {
            let v = am_bench::receiver::dot(s, &taps);
            out.write_all(&v.to_le_bytes()).map_err(|e| e.to_string())?;
        }
    }
    out.flush().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use am_bench::fixture::num;
    use std::f64::consts::TAU;

    #[test]
    fn export_preserves_rf_and_rejects_images() {
        for d in [16, 32, 64] {
            let taps = lowpass(d);
            let response = |hz: f64| {
                taps.iter()
                    .enumerate()
                    .map(|(i, t)| {
                        t * (TAU * hz * (i as f64 - 8. * d as f64) / (RATE * d as f64)).cos()
                    })
                    .sum::<f64>()
            };
            assert!((response(0.) - 1.).abs() < 1e-10);
            for hz in [760e3, 810e3, 860e3] {
                assert!((response(hz) - 1.).abs() < 0.001);
                assert!(response(RATE - hz).abs() < 0.0001);
            }
        }
    }

    #[test]
    fn standby_keeps_input_power_and_opens_the_output() -> Result<()> {
        let standby = board(0., "adapter-standby")?;
        let f = &standby.fixture;
        assert_eq!(f.probe_node(), "couple1");
        assert!(!f.parts.iter().any(|p| p["ref"] == "DP.gateLoad"));
        assert_eq!(f.terminals["power"]["standby"], true);
        let solver = &standby.solver;
        assert!(dot(&row(solver, "P39", "G35"), solver.state()).abs() < 1e-6);
        let idle = -dot(&row(solver, "DP.USB", "0"), solver.state());
        assert!(idle > 0.);
        let active = board(0., "adapter")?;
        let load = -dot(&row(&active.solver, "DP.USB", "0"), active.solver.state());
        assert!(idle < load);
        assert_eq!(active.fixture.get("PD.switch"), f.get("PD.switch"));
        assert_eq!(active.cv, standby.cv);
        Ok(())
    }

    #[test]
    fn controls_keep_tuning_and_switch_load() -> Result<()> {
        let base = board(0., "normal")?;
        let current = |r: &Receiver| dot(&row(&r.solver, "DP.shunt", "0"), r.solver.state());
        assert_eq!(num(base.fixture.get("DP.bridge"), "hysteresis_v"), 0.);
        for connection in ["quiet-feed", "open-c1"] {
            let r = board(7.5, connection)?;
            assert_eq!(r.cv, base.cv);
            assert_eq!(num(r.fixture.get("DP.bridge"), "hysteresis_v"), 0.0075);
            assert_eq!(
                r.fixture.parts.iter().any(|p| p["ref"] == "C1"),
                connection != "open-c1"
            );
            assert_eq!(
                r.fixture
                    .parts
                    .iter()
                    .find(|p| p["ref"] == "feed+")
                    .unwrap()["pins"][1]
                    == "power/out",
                connection != "quiet-feed"
            );
            assert!((current(&r) / current(&base) - 1.).abs() < 1e-5);
        }
        Ok(())
    }
}
