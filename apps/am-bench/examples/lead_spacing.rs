//! Recompute the complete field and the shot-noise startup at each spacing.
use am_bench::{fixture::Configuration, oscillation::startup_record, receiver::Receiver};
use circuit_core::Result;
use std::f64::consts::TAU;
fn main() -> Result<()> {
    println!(
        "tap,gap_mm,pair_pf,extension_mm,fast_pole_mhz,growth_per_cycle,final_rms_mv,peak_mhz,band_2_8_mv"
    );
    for arg in std::env::args().skip(1) {
        let (tap, wire) = arg.split_once('@').unwrap_or(("Q2", &arg));
        let gap = wire.parse().map_err(|_| "expected spacing in mm")?;
        let cfg = Configuration::wired_s9018(
            gap,
            match tap {
                "Q1" => 1,
                "Q2" => 2,
                "Q3" => 5,
                _ => return Err("expected Q1, Q2 or Q3".into()),
            },
        )?;
        let r = Receiver::new(&cfg)?;
        let g = &r.fixture.view["geometry"];
        let (growth, frequency) = r
            .solver
            .small_signal_poles()?
            .into_iter()
            .filter(|p| (2e6..=10e6).contains(&p.1))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .ok_or("no HF pole")?;
        let t = startup_record(&r)?;
        let rms = t["rms"].as_f64().unwrap();
        let peak = if rms < 1e-6 {
            String::new()
        } else {
            format!("{:.5}", t["hz"].as_f64().unwrap() / 1e6)
        };
        println!(
            "{tap},{gap},{:.6},{:.2},{:.5},{:.5},{:.6},{peak},{:.6}",
            g["leadSpacing"]["mutualPF"].as_f64().unwrap(),
            g["extensionMM"].as_f64().unwrap(),
            frequency / 1e6,
            (TAU * growth / frequency).exp() - 1.,
            rms * 1000.,
            t["hf"].as_f64().unwrap() * 1000.
        );
    }
    Ok(())
}
