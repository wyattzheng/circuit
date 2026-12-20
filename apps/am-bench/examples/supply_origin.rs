//! Control experiment on the complete two-stage board. Holding the switch
//! at its DC operating point leaves passive paths and receiver bias intact.
#[path = "support/supply_trace.rs"]
mod supply_trace;
use am_bench::detector::loaded_pair_with_adapter;
use circuit_core::Result;
use std::f64::consts::TAU;
use supply_trace::{Run, TUNE};

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let number = |i: usize, fallback: f64| -> Result<f64> {
        match args.get(i) {
            Some(x) => x.parse::<f64>().map_err(|e| e.to_string()),
            None => Ok(fallback),
        }
    };
    let fs = number(0, 800.)? * 1e6;
    let ms = number(1, 10.)?;
    let clock = number(2, 250000.)?;
    let carrier_mv = number(3, 0.)?;
    if args.len() > 4
        || ![200e6, 400e6, 800e6].contains(&fs)
        || !(10.0..=30.0).contains(&ms)
        || !(100000.0..=500000.0).contains(&clock)
        || !(0.0..=500.0).contains(&carrier_mv)
    {
        return Err("expected [sampling MHz 200/400/800] [duration ms 10..30] [switch Hz 100000..500000] [Q2 carrier mV RMS 0..500]".into());
    }
    let r = loaded_pair_with_adapter(clock, TUNE, false)?;
    let obs = [("P39", "G35"), ("c2", "guard"), ("bench_output", "G52")];
    let count = (ms * fs / 1e3).round() as usize;
    for pwm in [true, false] {
        let out = Run {
            fs,
            ms,
            pwm,
            carrier_mv,
        }
        .capture(&r, &obs)?;
        for (name, x) in ["rail", "q2c", "out"].into_iter().zip(out) {
            let mean = x.iter().sum::<f64>() / count as f64;
            let rms = (x.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / count as f64).sqrt();
            let win: Vec<_> = x
                .iter()
                .enumerate()
                .map(|(i, v)| (v - mean) * (1. - (TAU * i as f64 / count as f64).cos()))
                .collect();
            let band = |lo: f64, hi: f64| {
                let df = fs / count as f64;
                let power = ((lo / df).ceil() as usize..=(hi / df).floor() as usize)
                    .map(|k| {
                        let omega = TAU * k as f64 / count as f64;
                        let (mut a, mut b) = (0., 0.);
                        for (i, v) in win.iter().enumerate() {
                            let (sn, cs) = (omega * i as f64).sin_cos();
                            a += v * cs;
                            b += v * sn;
                        }
                        (a * a + b * b) * 2. / 1.5 / (count as f64).powi(2)
                    })
                    .sum::<f64>();
                power.sqrt()
            };
            println!(
                "pwm={pwm} {name} V RMS total {rms:.5e}, switch {:.5e}, RF {:.5e}, 1.5k {:.5e}, 3k {:.5e}",
                band(clock - 200., clock + 200.),
                band(TUNE - 200., TUNE + 200.),
                band(1400., 1650.),
                band(2800., 3300.)
            );
        }
    }
    Ok(())
}
