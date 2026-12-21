//! The passive, two-stage S9018 bench termination. No audio amplifier.
//! Pins in order: collector, detector output, local return.
use circuit_core::{Circuit, Result};
use circuit_elements::{Capacitor, Resistor, radio::TwoAp10};

pub const PINS: [&str; 3] = ["collector", "out", "return"];

pub fn detector(linear: bool) -> Result<Circuit> {
    with_load(linear, LOAD.map(|(_, v)| v))
}
pub(crate) const LOAD: [(&str, f64); 4] = [
    ("C3", 470e-12),
    ("R6", 47e3),
    ("R7", 100e3),
    ("C4", 470e-12),
];
pub(crate) fn with_load(linear: bool, [cin, rin, rout, cout]: [f64; 4]) -> Result<Circuit> {
    let mut c = Circuit::new();
    c.add("C_in", Capacitor(cin), ["collector", "input"])?;
    c.add("R_in", Resistor(rin), ["input", "return"])?;
    // Same junction and package as the bench D1. The control retains the
    // small-signal admittance but cannot perform frequency conversion.
    let d = TwoAp10 {
        saturation: 1.2e-6,
        thermal: 0.0346849818134659,
        junction_f: 0.9e-12,
    };
    c.add("Rs", Resistor(45.), ["input", "anode"])?;
    c.add("Cj", Capacitor(d.junction_f), ["anode", "out"])?;
    c.add("leak", Resistor(2e6), ["anode", "out"])?;
    if linear {
        c.add("D1", Resistor(d.thermal / d.saturation), ["anode", "out"])?;
    } else {
        c.add("D1", d, ["anode", "out"])?;
    }
    c.add("R_out", Resistor(rout), ["out", "return"])?;
    c.add("C_out", Capacitor(cout), ["out", "return"])?;
    Ok(c)
}

pub(crate) fn install(
    f: &mut crate::fixture::Fixture,
    collector: &str,
    config: &crate::fixture::Configuration,
) {
    let mut params = serde_json::json!({});
    for (id, default) in LOAD {
        params[id] = serde_json::json!(config.changes.get(id).copied().unwrap_or(default));
    }
    f.parts.push(serde_json::json!({
        "ref":"bench.detector", "type":"BenchDetector",
        "pins":[collector,"bench_output","G52"], "params":params
    }));
    f.terminals["detector"] = serde_json::json!({
        "ref":"bench.detector","input":collector,"output":"bench_output",
        "ground":"G52","responseGround":"G52"
    });
}

/// Two common-emitter stages, direct 10x probe at Q2.C, no dangling lead
/// or third stage. The detector is mounted on the local audio ground rail.
/// New detector lead geometry has not been surveyed.
pub fn loaded_pair(switch_hz: f64, tune_hz: f64) -> Result<crate::receiver::Receiver> {
    loaded_pair_with_adapter(switch_hz, tune_hz, true)
}

/// Disabling the input adapter is a control for the original ideal DC input.
pub fn loaded_pair_with_adapter(
    switch_hz: f64,
    tune_hz: f64,
    adapter: bool,
) -> Result<crate::receiver::Receiver> {
    use crate::{
        fields::Fields,
        fixture::{Fixture, S9018Bench},
        receiver::{Receiver, dot, row},
    };
    use std::f64::consts::TAU;
    if !(switch_hz.is_finite() && switch_hz > 0. && tune_hz.is_finite() && tune_hz > 0.) {
        return Err("invalid clock or tuning".into());
    }
    let mut cfg = S9018Bench::Pair
        .dp100_configuration(crate::fixture::BenchWiring::default().spacing_mm, 2)?;
    cfg.changes.insert("DP.bridge".into(), switch_hz);
    if !adapter {
        cfg.changes.insert("adapter".into(), 0.);
    }
    let mut fixture = Fixture::load(&cfg)?;
    let fields = Fields::new(&mut fixture)?;
    // Set the susceptance at the primary to zero, using this load's AC model.
    let init = Receiver::from_fields(fixture.clone(), Some(cfg.changes["CV"]), &fields)?;
    let feed = row(&init.solver, "van", "vac");
    let z = init.solver.harmonic(tune_hz, &feed, false)?;
    let (re, im) = z.split_at(feed.len());
    let (a, b) = (dot(&feed, re), dot(&feed, im));
    let cv = init.cv * 1e-12 + b / ((a * a + b * b) * TAU * tune_hz);
    if !(22e-12..=365e-12).contains(&cv) {
        return Err("outside tuning range".into());
    }
    fixture
        .parts
        .iter_mut()
        .find(|p| p["ref"] == "CV")
        .ok_or("missing tuning capacitor")?["params"]["farad"] = serde_json::json!(cv);
    Receiver::from_fields(fixture, Some(cv), &fields)
}
