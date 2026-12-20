//! Keep lead lengths and bias fixed. Rotate only the Q2.C wire.
use am_bench::{oscillation::Bench, receiver::variable};
use circuit_core::Result;
use serde_json::json;
fn main() -> Result<()> {
    let mut all = vec![];
    for gap in [3., 8., 2., 2.8] {
        let bench = Bench::with_gap(gap)?;
        for (load, bypass) in [(13., 0.), (13., 470.), (0., 0.)] {
            let params = [0., load, bypass];
            let r = bench.receiver(0., load, bypass)?;
            let s = &r.solver;
            let eq = s.equations();
            let node = |name| eq.index[&variable(s, name)];
            let pf = -eq.e[node("b1") * s.state().len() + node("c2")] * 1e12;
            let pole = s
                .small_signal_poles()?
                .into_iter()
                .filter(|p| p.1 > 2e6 && p.1 < 10e6)
                .max_by(|a, b| a.0.total_cmp(&b.0));
            let mut v = bench.measure(params, false)?;
            v["gap"] = json!(gap);
            v["coupling"] = json!(pf);
            v["pole"] = json!(pole);
            println!(
                "gap {gap} C={pf:.4} pF  load {load} bypass {bypass}  {pole:?}   {:.4} MHz   {:.6} mV",
                v["hz"].as_f64().unwrap() / 1e6,
                v["rms"].as_f64().unwrap() * 1000.
            );
            all.push(v);
        }
    }
    std::fs::write(
        "target/s9018-proximity.json",
        serde_json::to_vec(&all).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}
