//! Reproduce the S9018 startup experiment and generate offline observations.
use am_bench::oscillation::Bench;
use circuit_core::Result;
use std::{env, fs};
fn main() -> Result<()> {
    let bench = Bench::new()?;
    let mut data = vec![];
    let cases = [
        [0.32, 13., 0.],
        [0.32, 18., 0.],
        [0.32, 18., 470.],
        [0., 0., 0.],
        [0.32, 18., 47.],
        [0., 18., 0.],
        [0.32, 0., 0.],
    ];
    for full in [false, true] {
        for &params in &cases[..if full { 5 } else { cases.len() }] {
            let out = bench.measure(params, full)?;
            println!(
                "full={full} {params:?}  {:.5} MHz   {:.5} mV rms  2–8 MHz {:.5} mV",
                out["hz"].as_f64().unwrap() / 1e6,
                out["rms"].as_f64().unwrap() * 1e3,
                out["hf"].as_f64().unwrap() * 1e3
            );
            data.push(out);
        }
    }
    fs::write(
        env::args()
            .nth(1)
            .unwrap_or_else(|| "target/s9018-startup.json".into()),
        serde_json::to_vec(&data).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}
