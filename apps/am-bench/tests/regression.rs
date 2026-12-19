//! Slow end-to-end checks. Run with --release --ignored --test-threads=1.
use am_bench::{
    capture::Capture,
    fixture::{Configuration, Fixture, num},
    receiver::{Receiver, variable},
};
use serde_json::Value;
use std::path::PathBuf;

fn lines(src: &str) -> impl Iterator<Item = Value> + '_ {
    src.lines().map(|line| serde_json::from_str(line).unwrap())
}
fn layout(name: &str, tune: Option<f64>) -> Result<Receiver, String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/layouts")
        .join(format!("{name}.json"));
    let mut a: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let mut f = Fixture {
        tap: 3,
        parts: a["parts"].as_array_mut().unwrap().drain(..).collect(),
        terminals: a["terms"].take(),
        view: Value::Null,
    };
    f.contacts()?;
    Receiver::assemble(f, tune)
}
fn check(name: &str, got: f64, want: f64, abs: f64) {
    assert!(
        (got - want).abs() <= abs + want.abs() * 2e-6,
        "{name} {got} vs {want}"
    );
}
fn compare(r: &Receiver, a: &Value) -> Result<(), String> {
    check("tuning", r.cv, num(a, "cv"), 0.0001);
    check("gain", r.gain()?, num(a, "gain"), 1e-8);
    let s = &r.solver;
    let n = s.state().len();
    if let Some(rows) = a["rows"].as_object() {
        assert_eq!(n, num(a, "n") as usize);
        for (key, value) in rows {
            let v = variable(s, key);
            let j = s.equations().index[&v];
            check(key, s.value(&v)?, num(value, "bias"), 1e-10);
            check(key, s.equations().a[j * n + j], num(value, "A"), 1e-12);
            check(key, s.equations().e[j * n + j], num(value, "E"), 1e-18);
        }
    }
    if let Some(m) = a["mutuals"].as_u64() {
        let count = s
            .circuit()
            .parts()
            .iter()
            .filter(|i| i.origin.as_ref().is_some_and(|o| o.rule == "Induction"))
            .count();
        assert_eq!(count, m as usize)
    }
    Ok(())
}
#[test]
fn wiring() -> Result<(), String> {
    for index in 0..6 {
        for open in [false, true] {
            let f = Fixture::load(&Configuration {
                index,
                open,
                ..Default::default()
            })?;
            let key = if index >= 3 { "J4" } else { "J3" };
            assert_eq!(
                f.parts.iter().find(|p| p["ref"] == key).unwrap()["pins"][1]
                    .as_str()
                    .unwrap()
                    .starts_with("open."),
                open
            );
            assert_eq!(f.parts.iter().any(|p| p["ref"] == "Insulation.50b"), open);
        }
    }
    Ok(())
}
#[test]
#[ignore = "3D field and nonlinear bias"]
fn all_boards() -> Result<(), String> {
    for (k, a) in lines(include_str!("reference/after.jsonl")).enumerate() {
        eprintln!("board {k}");
        let cfg = Configuration {
            index: k / 2,
            cells: k % 2 == 1,
            ..Default::default()
        };
        let r = if k < 12 {
            Receiver::new(&cfg)?
        } else {
            layout(&format!("place-{k}"), None)?
        };
        compare(&r, &a)?
    }
    Ok(())
}
#[test]
#[ignore = "DC, gain and energy terms"]
fn probes() -> Result<(), String> {
    for a in lines(include_str!("reference/probes.jsonl")) {
        let spec = &a["spec"];
        eprintln!("probe {spec}");
        let mut config = Configuration {
            index: num(spec, "i") as usize,
            open: spec["layout"]["plugDepth"] == -6,
            tank: spec["config"]["ifCoupled"] == false,
            flip: spec["config"]["polarity"] == -1,
            ..Default::default()
        };
        if let Some(cv) = spec["config"]["cv"].as_f64() {
            config.changes.insert("CV".into(), cv * 1e-12);
        }
        compare(&Receiver::new(&config)?, &a)?
    }
    Ok(())
}
#[test]
#[ignore = "insertion depth"]
fn insertion() -> Result<(), String> {
    for a in lines(include_str!("reference/gain.jsonl")) {
        let i = num(&a, "i") as usize;
        let depth = num(&a, "depth") as i32;
        eprintln!("pin {i} {depth}");
        let cv = num(&a, "cv") * 1e-12;
        let r = if matches!(depth, 4 | -6) {
            let mut config = Configuration {
                index: i,
                open: depth < 0,
                ..Default::default()
            };
            config.changes.insert("CV".into(), cv);
            Receiver::new(&config)?
        } else {
            layout(&format!("depth-{depth}"), Some(cv))?
        };
        assert_eq!(r.solver.rightmost_pole()? < 0., a["valid"] == true);
        compare(&r, &a)?
    }
    Ok(())
}
#[test]
#[ignore = "four wideband blocks"]
fn windows() -> Result<(), String> {
    for index in [0, 5] {
        let mut bench = Capture::new(&Configuration {
            index,
            ..Default::default()
        })?;
        for a in lines(include_str!("reference/waveforms.jsonl")).filter(|a| a["i"] == index) {
            bench.advance()?;
            assert_eq!(bench.seq, num(&a, "seq") as usize + 1);
            let codes = &bench.record.as_ref().unwrap().codes;
            assert_eq!(codes.len(), 50000);
            assert!(codes.windows(2).any(|r| r[0] != r[1]));
            for (k, key) in ["samples", "bnc", "railSamples"].iter().enumerate() {
                let mut peak = 0f64;
                for (j, start) in [0, 25000, 49992].iter().enumerate() {
                    for n in 0..8 {
                        let x = bench.traces[k * 50000 + start + n] as f32 as f64;
                        let y = a[key][j][n].as_f64().unwrap();
                        peak = peak.max((x - y).abs())
                    }
                }
                eprintln!("window {index}/{} {key} max deviation {peak:e}", bench.seq);
                assert!(peak < 1e-6)
            }
            for state in [&bench.displays.scope, &bench.displays.supply] {
                assert!(state.row_pc.iter().any(|x| *x > 0.));
                assert!(state.rgba.chunks_exact(4).all(|p| p[3] == 255))
            }
        }
    }
    Ok(())
}
