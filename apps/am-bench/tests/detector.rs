use am_bench::supply::SupplyState;
use am_bench::{
    detector::loaded_pair,
    fixture::num,
    receiver::{dot, row},
    supply::SupplyDrive,
};
use circuit_core::Result;
use serde_json::json;

#[test]
fn physical_pair_has_one_probe_and_a_passive_detector() -> Result<()> {
    let r = loaded_pair(249927.3, 810000.)?;
    let f = &r.fixture;
    let part = |id: &str| f.parts.iter().find(|p| p["ref"] == id).unwrap();
    assert_eq!(f.probe_node(), "c2");
    assert_eq!(part("clip")["pins"], json!(["guard", "vac"]));
    assert_eq!(
        part("bench.detector")["pins"],
        json!(["c2", "bench_output", "G52"])
    );
    assert_eq!(f.terminals["detector"]["output"], "bench_output");
    assert!(f.terminals.get("phone").is_none());
    assert!(f.parts.iter().all(|p| !matches!(
        p["ref"].as_str(),
        Some("QX" | "HP" | "I.af" | "CB1" | "CB2" | "probe.extension" | "test.collector" | "D1")
    )));
    assert_eq!(num(f.get("DP.USB"), "volt"), 20.);
    assert_eq!(part("PD.switch")["pins"], json!(["pd_drain", "pd_ref"]));
    assert_eq!(part("PD.Cps")["pins"], json!(["pd_drain", "0"]));
    assert_eq!(part("surface")["pins"][10], "pd_ref");
    assert_eq!(part("PD.Cscope")["pins"], json!(["pd_ref", "guard"]));
    assert_eq!(
        num(f.get("PD.switch"), "output_v"),
        num(f.get("DP.USB"), "volt")
    );
    assert!(num(f.get("DP.gateLoad"), "ampere") > 0.);
    assert_eq!(num(f.get("DP.bridge"), "frequency"), 249927.3);
    assert_eq!(num(f.get("C1"), "farad"), 100e-12);
    assert_eq!(num(f.get("C2"), "farad"), 22e-12);
    let s = &r.solver;
    let feed = row(s, "van", "vac");
    let z = s.harmonic(810000., &feed, false)?;
    let (a, b) = z.split_at(feed.len());
    assert!(dot(&feed, b).abs() < dot(&feed, a).abs() * 1e-4);
    assert!(dot(&row(s, "bench_output", "G52"), s.state()).abs() < 1e-6);
    assert!((3.7..4.).contains(&dot(&row(s, "c2", "guard"), s.state())));
    let w = s.stream(800e6, 810000., None)?;
    let supply = SupplyDrive::new(&r, &w, 800e6)?;
    let mut state = SupplyState::default();
    state.bridge.duty = supply.initial_duty();
    assert!((0.28..0.32).contains(&state.bridge.duty));
    let mut drive = vec![0.; w.n];
    supply.advance(&mut state, &vec![0.; w.n], &mut drive)?;
    assert!(drive.iter().any(|v| v.abs() > 0.));
    assert!(state.adapter.reservoir_delta_v < 0.);
    assert_eq!(state.adapter.pulses, 0);
    Ok(())
}

#[test]
fn workbench_opens_on_the_loaded_direct_probe() -> Result<()> {
    use am_bench::fixture::{BenchWiring, Fixture, S9018Bench};
    let wiring = BenchWiring::default();
    for (board, collector, taps) in [
        (S9018Bench::Pair, "c2", &[1, 2, 4][..]),
        (S9018Bench::Triple, "c3", &[1, 2, 4, 5][..]),
    ] {
        for &tap in taps {
            let mut cfg = board.configuration(wiring.spacing_mm, tap)?;
            assert_eq!(cfg.wiring, Some(wiring));
            let f = Fixture::load(&cfg)?;
            let part = |name: &str| f.parts.iter().find(|p| p["ref"] == name).unwrap();
            assert_eq!(part("clip")["pins"], json!(["guard", "vac"]));
            let point =
                |v: &serde_json::Value| serde_json::from_value::<[f64; 3]>(v.clone()).unwrap();
            assert_eq!(
                point(&f.view["shape"]["g"]),
                point(&f.get("var-")["route"][0])
            );
            assert!((num(f.get("clip"), "mm") - num(&f.view["shape"], "length")).abs() < 1e-6);
            assert_eq!(
                part("bench.detector")["pins"],
                json!([collector, "bench_output", "G52"])
            );
            assert_eq!(
                f.get("bench.detector"),
                &json!({"C3":470e-12,"R6":47e3,"R7":100e3,"C4":470e-12})
            );
            assert!(f.parts.iter().all(|p| !matches!(
                p["ref"].as_str(),
                Some("test.collector" | "probe.extension" | "HP" | "I.af")
            )));
            assert_eq!(f.get("PD.switch")["output_v"], 20.);
            assert_eq!(f.get("DP.bridge")["frequency"], 249927.3);
            assert_eq!(f.get("Ls")["henry"], 30e-6);
            assert_eq!(f.get("CV")["farad"], 86.014e-12);
            assert_eq!(part("pin.probe")["pins"][0], f.probe_node());
            if tap == 4 {
                assert_eq!(f.probe_node(), "bench_output");
                cfg.changes.insert("R7".into(), 56e3);
                assert_eq!(Fixture::load(&cfg)?.get("bench.detector")["R7"], 56e3);
            }
        }
    }
    Ok(())
}
