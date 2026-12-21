//! Battery powered pair with the probe ground on the local detector rail.
//! Only passive wiring changes between cases. See README for estimates.
use super::Fields;
use crate::fixture::{Fixture, S9018Bench, num, pins};
use crate::receiver::Receiver;
use circuit_core::Result;
use serde_json::json;

fn load(extra: f64) -> Result<Fixture> {
    let mut c = S9018Bench::Pair.configuration(50., 2)?;
    c.changes.insert("ground_mm".into(), extra);
    let f = Fixture::load(&c)?;
    assert!(!f.terminals["power"]["bridge"].is_string());
    assert_eq!(f.probe_node(), "c2");
    Ok(f)
}

// Remove the entire feedback branch before the 3D field calculation.
fn remove_winding(f: &mut Fixture) {
    f.parts.retain(|p| {
        !matches!(
            p["ref"].as_str(),
            Some("Lf" | "winding.feedback" | "tick_hot" | "tick_cold" | "Cfb" | "Rfb")
        )
    });
    let field = f
        .parts
        .iter_mut()
        .find(|p| p["ref"] == "loopField")
        .unwrap();
    field["pins"]
        .as_array_mut()
        .unwrap()
        .retain(|id| id != "Lf");
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Link {
    On,
    Lifted,
    Absent,
}

fn set(f: &mut Fixture, state: Link, damp: bool) {
    if state == Link::Lifted {
        f.parts.iter_mut().find(|p| p["ref"] == "Rfb").unwrap()["pins"][1] = json!("free");
        f.parts.push(
            json!({"ref":"Rins","type":"Resistor","pins":["free","G18"],"params":{"ohm":1e12}}),
        );
    }
    if !damp {
        f.bypass_stopper();
    }
}
// Block transfer to the two secondary-lead terminals without reducing their
// diagonal capacitive load. Only used as a numerical causality control.
fn isolate(f: &Fixture, h: &mut Fields) {
    let ends = |key: &str| pins(f.parts.iter().find(|p| p["ref"] == key).unwrap());
    let shield = ends("probe.shield");
    let lead = ends("lead3");
    let pair = |a: &String, b: &String| shield.contains(a) && lead.contains(b);
    let mut removed = 0.;
    for (a, b, c, src) in std::mem::take(&mut h.electric.edges) {
        if pair(&a, &b) || pair(&b, &a) {
            removed += c;
            h.electric.edges.push((a, "0".into(), c, src.clone()));
            h.electric.edges.push((b, "0".into(), c, src));
        } else {
            h.electric.edges.push((a, b, c, src));
        }
    }
    assert!(removed > 0.);
    println!(
        "Probe return to secondary terminals: {:.4} pF",
        removed * 1e12
    );
}

fn run(
    f: &Fixture,
    h: &Fields,
    link: Link,
    damp: bool,
    stride: usize,
    tag: &str,
) -> Result<(f64, f64)> {
    let mut u = f.clone();
    set(&mut u, link, damp);
    let r = Receiver::from_fields(u, Some(num(f.get("CV"), "farad")), h)?;
    let poles = r.solver.small_signal_poles()?;
    let growth = poles
        .iter()
        .filter(|(_, f)| *f > 12e6 && *f < 22e6)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .copied();
    let rate = crate::signals::RATE * stride as f64;
    let mut v = crate::oscillation::startup_selected(
        &r,
        rate,
        163840 * stride,
        2000 * stride,
        9001,
        None,
        "bnc",
    )?;
    // Input-referred 10x probe voltage at the BNC, before ADC quantization.
    for x in &mut v {
        *x *= 10.;
    }
    let mut info = crate::oscillation::analyze_trace(&v, stride);
    let mhz = info["hz"].as_f64().ok_or("invalid peak")? / 1e6;
    let mv = info["probe_hf"].as_f64().ok_or("invalid HF voltage")? * 1000.;
    let resistor = if damp { "series" } else { "bypass" };
    let key = format!(
        "{}-{link:?}-{resistor}-{tag}-{stride}",
        num(f.get("clip"), "extension_mm")
    );
    println!("{key} {growth:?} {mhz:.5} MHz {mv:.6} mV");
    if let Some(dir) = std::env::var_os("AM_RETURN_DIR") {
        info["pole"] = json!(growth);
        info["shield_pf"] = f.view["geometry"]["leadSpacing"]["shieldPF"].clone();
        info["clip_h"] = f.get("clip")["henry"].clone();
        std::fs::write(
            std::path::Path::new(&dir).join(format!("{key}.json")),
            info.to_string(),
        )
        .map_err(|e| e.to_string())?;
    }
    Ok((mhz, mv))
}

#[test]
fn clip_geometry_is_reversible() -> Result<()> {
    let mut f = load(0.)?;
    let original = f.get("clip").clone();
    assert!(f.clip_to_detector(-1.).is_err());
    f.clip_to_detector(500.)?;
    let extended = f.get("clip");
    assert!((num(extended, "mm") - num(&original, "mm") - 500.).abs() < 1e-6);
    assert!(num(extended, "henry") > num(&original, "henry"));
    assert!(num(extended, "ohm") > num(&original, "ohm"));
    assert_eq!(extended["route"], f.view["shape"]["path"]);
    f.clip_to_detector(0.)?;
    for field in ["mm", "ohm", "henry"] {
        assert!((num(f.get("clip"), field) / num(&original, field) - 1.).abs() < 1e-8);
    }
    Ok(())
}

#[test]
#[ignore = "single-board nonlinear startup and ground-lead controls"]
fn ground_return() -> Result<()> {
    let mut peaks = vec![];
    for mm in [0., 500.] {
        for coil in [true, false] {
            let mut f = load(mm)?;
            if !coil {
                remove_winding(&mut f);
            }
            let mut h = Fields::new(&mut f)?;
            if coil {
                let base = run(&f, &h, Link::On, false, 4, "normal")?;
                let lifted = run(&f, &h, Link::Lifted, false, 4, "normal")?;
                let series = run(&f, &h, Link::On, true, 4, "normal")?;
                assert!(base.1 > 10. && lifted.1 > 10. && series.1 < 0.01);
                peaks.push(base);
                // No capacitive return from the PC, same clip and shield geometry.
                let mut floating = f.clone();
                floating
                    .parts
                    .retain(|p| p["ref"] != "pc_coupling" && p["ref"] != "usb_return");
                run(&floating, &h, Link::On, false, 4, "floating")?;
                isolate(&f, &mut h);
                let blocked = run(&f, &h, Link::On, false, 4, "isolated")?;
                assert!(blocked.1 < 0.01);
            } else {
                let absent = run(&f, &h, Link::Absent, false, 4, "normal")?;
                assert!(absent.1 > 10. && (12.0..22.).contains(&absent.0));
            }
        }
    }
    assert!(peaks[1].0 < peaks[0].0 && peaks[1].1 > peaks[0].1);
    Ok(())
}

#[test]
#[ignore = "halve the transient time step, keeping the window length fixed"]
fn step_convergence() -> Result<()> {
    for mm in [0., 500.] {
        let mut f = load(mm)?;

        let h = Fields::new(&mut f)?;
        let a = run(&f, &h, Link::On, false, 4, "normal")?;
        let b = run(&f, &h, Link::On, false, 8, "normal")?;
        assert!((a.0 / b.0 - 1.).abs() < 0.005 && (a.1 / b.1 - 1.).abs() < 0.05);
    }
    Ok(())
}
