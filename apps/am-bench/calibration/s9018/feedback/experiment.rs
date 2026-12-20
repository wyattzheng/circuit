//! Three-stage bench. No injected radio station or prescribed feedback capacitor.
#[path = "../../../examples/support/supply_trace.rs"]
mod supply_trace;

use super::Fields;
use crate::{
    fixture::{Fixture, S9018Bench},
    oscillation::startup,
    receiver::{Receiver, dot},
    signals::Transform,
};
use circuit_core::Result;
use serde_json::json;
use std::f64::consts::TAU;

const RATE: f64 = 200e6;
const STANDARD_DIAL: [f64; 2] = [83.87, 48.51762864];
const DIAL: [f64; 2] = [94.19, 51.875];
const CENTERS: [f64; 2] = [807., 1008.];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Layout {
    Standard,
    LongLead,
    OpenLink,
    Isolated,
    LowerC1,
    BypassQ2,
}

struct Bench {
    fixture: Fixture,
    fields: Fields,
}

impl Bench {
    fn new(layout: Layout) -> Result<Self> {
        let mut cfg = S9018Bench::Triple.configuration(50., 1)?;
        if layout == Layout::OpenLink {
            cfg.changes.insert("link_open".into(), 1.);
        }
        if layout == Layout::LowerC1 {
            cfg.changes.insert("C1".into(), 85.5e-12);
        }
        if layout == Layout::BypassQ2 {
            cfg.changes.insert("CB2".into(), 470e-12);
        }
        let mut fixture = Fixture::load(&cfg)?;
        if layout != Layout::Standard {
            fixture
                .parts
                .iter_mut()
                .find(|p| p["ref"] == "Ls")
                .ok_or("missing secondary")?["induction"]["direction"] = json!(-1.);
            // A hypothetical equipotential Q3.C lead. Coordinates in mm.
            let angle = 50_f64.to_radians();
            let end = [40.64 - 81. * angle.sin(), 25., -10.16 - 81. * angle.cos()];
            fixture.parts.push(json!({
                "ref":"diag.471", "type":"Geometry", "pins":["c3"],
                "params":{"type":"ConductivePath","kind":"pin","radius":0.24,
                    "route":[[40.64,9.,-10.16],[40.64,25.,-10.16],end]}
            }));
        }
        let mut fields = Fields::new(&mut fixture)?;
        let pair = |a: &str, b: &str| a == "c3" && matches!(b, "ph" | "wh" | "van");
        let mut farads = 0.;
        for (a, b, c, ids) in std::mem::take(&mut fields.electric.edges) {
            if pair(&a, &b) || pair(&b, &a) {
                farads += c;
                if layout == Layout::Isolated {
                    // Remove only transfer, retaining both diagonal capacitances.
                    fields.electric.edges.push((a, "0".into(), c, ids.clone()));
                    fields.electric.edges.push((b, "0".into(), c, ids));
                    continue;
                }
            }
            fields.electric.edges.push((a, b, c, ids));
        }
        println!(
            "{layout:?} Q3.C to primary before isolation: {:.3} fF",
            farads * 1e15
        );
        Ok(Self { fixture, fields })
    }

    fn tune(&self, pf: f64) -> Result<Receiver> {
        let mut fixture = self.fixture.clone();
        fixture
            .parts
            .iter_mut()
            .find(|p| p["ref"] == "CV")
            .ok_or("missing CV")?["params"]["farad"] = json!(pf * 1e-12);
        Receiver::from_fields(fixture, Some(pf * 1e-12), &self.fields)
    }
}

fn free_run(r: &Receiver) -> Result<(f64, Option<f64>)> {
    // S9018 shot noise for 25 us, then 1.575 ms at DC bias alone.
    let y = startup(r, RATE, 320_000, 5000, 4099)?;
    let tail = &y[y.len() * 2 / 3..];
    let mv = (dot(tail, tail) / tail.len() as f64).sqrt() * 1000.;
    let crossings: Vec<_> = tail
        .windows(2)
        .enumerate()
        .filter(|(_, p)| p[0] < 0. && p[1] >= 0.)
        .map(|(i, p)| i as f64 - p[0] / (p[1] - p[0]))
        .collect();
    let khz = (mv > 0.001 && crossings.len() > 2).then(|| {
        RATE / 1000. * (crossings.len() - 1) as f64
            / (crossings[crossings.len() - 1] - crossings[0])
    });
    println!("CV {:.5} pF, tail {mv:.6} mV RMS, {khz:?} kHz", r.cv);
    Ok((mv, khz))
}

#[test]
#[ignore = "full nonlinear startup and feedback controls"]
fn startup_controls() -> Result<()> {
    use Layout::*;
    for layout in [Standard, LongLead, OpenLink, Isolated, LowerC1, BypassQ2] {
        let bench = Bench::new(layout)?;
        let dial = if layout == Standard {
            STANDARD_DIAL
        } else {
            DIAL
        };
        for (pf, center) in dial.into_iter().zip(CENTERS) {
            let (mv, khz) = free_run(&bench.tune(pf)?)?;
            match layout {
                LongLead => {
                    assert!(mv > 30.);
                    assert!((khz.unwrap() - center).abs() < 2.);
                }
                Standard | OpenLink | Isolated => assert!(mv < 0.001),
                LowerC1 if pf == DIAL[0] => assert!(mv < 0.001),
                LowerC1 | BypassQ2 => assert!(mv > 30. && khz.is_some()),
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "nonlinear dial sweep"]
fn dial_sweep() -> Result<()> {
    let bench = Bench::new(Layout::LongLead)?;
    for pf in [122.09, 100., 85., 75., 65., 58., 42., 32.] {
        let (mv, khz) = free_run(&bench.tune(pf)?)?;
        if pf >= 100. {
            assert!(mv < 0.001);
        } else {
            assert!(mv > 30. && khz.is_some());
        }
    }
    Ok(())
}

// 10 MS/s trace, 4 ms periodic Hann, 50% overlap, one-sided power.
fn band_mv(trace: &[f64], center_khz: f64) -> f64 {
    const WIN: usize = 40_000;
    const N: usize = WIN.next_power_of_two();
    let fft = Transform::new(N);
    let mut window = vec![0.; N];
    let zeros = vec![0.; N];
    let (mut re, mut im) = (zeros.clone(), zeros.clone());
    let mut count = 0;
    let mut power = 0.;
    for samples in trace.windows(WIN).step_by(WIN / 2) {
        for (i, &v) in samples.iter().enumerate() {
            window[i] = v * (0.5 - 0.5 * (TAU * i as f64 / WIN as f64).cos());
        }
        fft.apply(&window, &zeros, &mut re, &mut im, 1);
        for i in 0..N / 2 {
            if (i as f64 * 10_000. / N as f64 - center_khz).abs() < 4.5 {
                power += re[i] * re[i] + im[i] * im[i];
            }
        }
        count += 1;
    }
    assert!(count > 0);
    1000. * (2. * power / (count as f64 * WIN as f64 * N as f64 * 0.375)).sqrt()
}

#[test]
fn integrated_band_voltage() {
    let trace: Vec<_> = (0..80_000)
        .map(|i| 0.001 * 2f64.sqrt() * (TAU * 807. * i as f64 / 10_000.).sin())
        .collect();
    assert!((band_mv(&trace, 807.) - 1.).abs() < 1e-5);
    assert!(band_mv(&trace, 1008.) < 1e-5);
}

#[test]
#[ignore = "six full supply transients at 200 MS/s"]
fn supply_spectra() -> Result<()> {
    use Layout::*;
    let drive = supply_trace::Run {
        fs: RATE,
        ms: 8.,
        pwm: true,
        carrier_mv: 0.,
    };
    for (layout, dial) in [
        (LongLead, DIAL),
        (Standard, STANDARD_DIAL),
        (OpenLink, [84.47281, 48.94043]),
    ] {
        let bench = Bench::new(layout)?;
        for (pf, center) in dial.into_iter().zip(CENTERS) {
            let r = bench.tune(pf)?;
            let y = drive.capture(&r, &[("c1", "guard")])?;
            let trace: Vec<_> = y[0]
                .chunks_exact(20)
                .map(|x| x.iter().sum::<f64>() / 20.)
                .collect();
            let mv = band_mv(&trace, center);
            println!("{layout:?} CV {pf} pF, {center} ± 4.5 kHz, {mv:.3} mV RMS");
            if layout == LongLead {
                assert!(mv > 30.);
            } else {
                assert!((1.0..10.0).contains(&mv));
            }
        }
    }
    Ok(())
}
