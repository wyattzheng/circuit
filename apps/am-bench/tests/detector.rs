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
            let xyz =
                |p: &serde_json::Value| serde_json::from_value::<[f64; 3]>(p.clone()).unwrap();
            let pair = board == S9018Bench::Pair;
            assert_eq!(cfg.cells, pair);
            assert_eq!(f.view["bench"]["cells"], pair);
            if pair {
                assert_eq!(part("clip")["pins"], json!(["guard", "G52"]));
                assert_eq!(
                    xyz(&f.view["shape"]["g"]),
                    xyz(&part("rail.G.52")["contacts"][0]["at"])
                );
                assert_eq!(f.terminals["power"]["cells"].as_array().unwrap().len(), 4);
                assert_eq!(f.get("CV")["farad"], 124e-12);
                assert_eq!(part("C2")["pins"], json!(["couple2", "series"]));
                assert_eq!(part("pin.Cin21")["pins"], json!(["series"]));
                assert_eq!(part("Rseries")["pins"], json!(["series", "b2"]));
                assert_eq!(f.get("Rseries")["ohm"], 5100.);
                assert_eq!(f.get("C104")["farad"], 100e-9);
                assert_eq!(part("Cfb")["pins"], json!(["c1", "cap_fb"]));
                assert_eq!(f.get("Cfb")["farad"], 470e-12);
                assert_eq!(part("Rfb")["pins"], json!(["cap_fb", "tail"]));
                assert_eq!(f.get("Rfb")["ohm"], 20000.);
                assert_eq!(part("Lf")["induction"]["turns"], 3.);
                assert_eq!(part("probe.shield")["pins"], json!(["guard", "shell"]));
                assert_eq!(part("braid")["pins"], json!(["guard", "shell"]));
                assert_eq!(part("usb_return")["pins"], json!(["shell", "pc"]));
                assert_eq!(part("pc_coupling")["pins"], json!(["pc", "0"]));
                assert_eq!(f.get("probe.shield")["route"], f.view["shape"]["coax"]);
                assert!(f.parts.iter().all(|p| !matches!(
                    p["ref"].as_str(),
                    Some("bridge" | "DP.bridge" | "PD.switch")
                )));
                assert_eq!(f.get("clip")["extension_mm"], 0.);
            } else {
                assert_eq!(part("clip")["pins"], json!(["guard", "vac"]));
                assert_eq!(xyz(&f.view["shape"]["g"]), xyz(&f.get("var-")["route"][0]));
                assert_eq!(f.get("PD.switch")["output_v"], 20.);
                assert_eq!(f.get("DP.bridge")["frequency"], 249927.3);
                assert_eq!(f.get("CV")["farad"], 86.014e-12);
            }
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
            assert_eq!(f.get("Ls")["henry"], 30e-6);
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

#[test]
fn probe_ground_and_stopper_do_not_move_the_tip() -> Result<()> {
    use am_bench::fixture::{Fixture, S9018Bench};
    let mut config = S9018Bench::Pair.configuration(50., 2)?;
    let original = Fixture::load(&config)?;
    config.changes.insert("ground_mm".into(), 500.);
    config.changes.insert("series_bypass".into(), 1.);
    config.changes.insert("Rfb".into(), 47000.);
    let long = Fixture::load(&config)?;
    assert_eq!(long.probe_node(), original.probe_node());
    assert_eq!(long.view["shape"]["g"], original.view["shape"]["g"]);
    assert!((num(long.get("clip"), "mm") - num(original.get("clip"), "mm") - 500.).abs() < 1e-6);
    assert_eq!(long.get("Rfb")["ohm"], 47000.);
    assert!(
        long.parts
            .iter()
            .any(|p| p["ref"] == "bridge" && p["pins"] == json!(["series", "b2"]))
    );
    config.changes.insert("link_open".into(), 1.);
    let open = Fixture::load(&config)?;
    assert_eq!(open.view["bench"]["connected"], false);
    assert!(
        open.parts
            .iter()
            .all(|p| !matches!(p["ref"].as_str(), Some("C2" | "pin.Cin21" | "pin.Cin20")))
    );
    Ok(())
}
