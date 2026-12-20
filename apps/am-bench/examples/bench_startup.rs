//! Unloaded RF test with the ground clip on the board. No station, forced tone or added capacitance.
use am_bench::{
    fixture::S9018Bench,
    oscillation::startup_from,
    receiver::{Receiver, variable},
};
use circuit_core::Result;
fn main() -> Result<()> {
    println!("gap_mm,link,source,q1_cb_pf,q2_cb_pf,pair_pf,peak_mhz,band_2_8_mv");
    for arg in std::env::args().skip(1) {
        let (arg, open) = arg
            .strip_suffix("-open")
            .map_or((arg.as_str(), false), |s| (s, true));
        let mm = arg
            .parse()
            .map_err(|_| "expected a gap in mm, optionally followed by -open")?;
        let mut cfg = S9018Bench::Pair.rf_test(mm, 2)?;
        if open {
            cfg.changes.insert("link_open".into(), 1.);
        }
        let r = Receiver::new(&cfg)?;
        let s = &r.solver;
        let system = s.equations();
        let node = |x| system.index[&variable(s, x)];
        let cap = |a, b| -system.e[node(a) * s.state().len() + node(b)] * 1e12;
        let field = &r.fixture.view["geometry"]["leadSpacing"]["mutualPF"];
        for id in ["Q1", "Q2"] {
            let t = startup_from(&r, Some(id))?;
            let hf = t["hf"].as_f64().ok_or("invalid band power")?;
            let hz = t["hz"].as_f64().ok_or("invalid peak")?;
            let peak = if t["rms"].as_f64().ok_or("invalid trace")? > 1e-6 {
                format!("{:.5}", hz / 1e6)
            } else {
                String::new()
            };
            println!(
                "{mm},{},{id},{:.5},{:.5},{field},{peak},{:.6}",
                if open { "open" } else { "closed" },
                cap("c1", "b1"),
                cap("c2", "b2"),
                hf * 1000.
            );
        }
    }
    Ok(())
}
