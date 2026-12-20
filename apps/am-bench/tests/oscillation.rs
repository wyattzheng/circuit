use am_bench::{
    fixture::{Configuration, Fixture, num},
    oscillation::{Bench, startup},
};
use circuit_core::Result;

#[test]
fn rewound_bench_has_separate_input_and_bypass() -> Result<()> {
    let mut c = Configuration::measured_s9018()?;
    let baseline = Fixture::load(&c)?;
    assert_eq!(baseline.tap, 2);
    assert_eq!(baseline.terminals["scope"]["tips"][2], "c2");
    assert_eq!(num(baseline.get("C1"), "farad"), 100e-12);
    assert_eq!(num(baseline.get("C2"), "farad"), 22e-12);
    assert_eq!(num(baseline.get("CB3"), "farad"), 470e-12);
    assert_eq!(num(baseline.get("Ls"), "henry"), 30e-6);
    assert!(
        baseline
            .parts
            .iter()
            .all(|p| !matches!(p["ref"].as_str(), Some("CB1" | "CB2" | "CX" | "J4")))
    );
    c.changes.insert("CB1".into(), 470e-12);
    let f = Fixture::load(&c)?;
    let cb = f.parts.iter().find(|p| p["ref"] == "CB1").unwrap();
    assert_eq!(cb["pins"], serde_json::json!(["b1", "e1"]));
    assert_eq!(f.get("C1"), baseline.get("C1"));
    Ok(())
}

#[test]
#[ignore = "3D electrostatics and nonlinear startup, run in release mode"]
fn shot_noise_seeds_an_oscillation_only_with_feedback() -> Result<()> {
    let bench = Bench::new()?;
    let r = bench.receiver(0.32, 13., 0.)?;
    assert!(r.solver.rightmost_pole()? > 0.);
    let quiet = startup(&r, 200e6, 50000, 0, 9001)?;
    assert!(
        quiet.iter().all(|&x| x == 0.),
        "an unexcited bias point should be stationary"
    );
    for seed in [9001, 441] {
        let x = startup(&r, 200e6, 100000, 5000, seed)?;
        let y = &x[75000..];
        let cycles = y.windows(2).filter(|w| w[0] < 0. && w[1] >= 0.).count();
        assert!((710..800).contains(&cycles), "{cycles} cycles in 125 us");
        let rms = (y.iter().map(|v| v * v).sum::<f64>() / y.len() as f64).sqrt();
        assert!((0.28..0.4).contains(&rms), "{rms} V");
    }
    for (feedback, input, bypass) in [(0., 0., 0.), (0., 13., 0.), (0.32, 13., 470.)] {
        let stable = bench.receiver(feedback, input, bypass)?;
        assert!(stable.solver.rightmost_pole()? < 0.);
        let y = startup(&stable, 200e6, 50000, 5000, 9001)?;
        assert!(y[45000..].iter().all(|v| v.abs() < 1e-4));
    }
    Ok(())
}

#[test]
#[ignore = "two fresh 3D field solves, run in release mode"]
fn rotating_the_collector_lead_changes_startup() -> Result<()> {
    let near = Bench::with_gap(3.)?.measure([0., 13., 0.], false)?;
    let far = Bench::with_gap(8.)?.measure([0., 13., 0.], false)?;
    assert!(near["coupling"].as_f64().unwrap() > far["coupling"].as_f64().unwrap());
    assert!((5.8e6..6.3e6).contains(&near["hz"].as_f64().unwrap()));
    assert!(near["hf"].as_f64().unwrap() > 0.25);
    assert!(far["hf"].as_f64().unwrap() < 1e-6);
    Ok(())
}
