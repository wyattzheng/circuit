//! Battery S9018 pair. The physical return path determines the field solve.
//! External cable impedances are estimates from calibration/s9018/return.
use super::{
    Configuration, Fixture, Result,
    bench_leads::{part, tube},
    json, num,
};

pub(super) fn install(f: &mut Fixture, c: &Configuration) -> Result<()> {
    let extra = c.changes.get("ground_mm").copied().unwrap_or(0.);
    f.clip_to_detector(extra)?;
    // The capacitor end stays on its own strip when the stopper is bypassed.
    if f.parts.iter().any(|p| p["ref"] == "C2") {
        part(f, "C2")?["pins"][1] = json!("series");
        part(f, "pin.Cin21")?["pins"][0] = json!("series");
    }
    for (key, ends, default) in [
        ("Rseries", ["series", "b2"], 5100.),
        ("C104", ["P39", "G35"], 100e-9),
        ("Cfb", ["c1", "cap_fb"], 470e-12),
        ("Rfb", ["cap_fb", "tail"], 20000.),
    ] {
        let value = c.changes.get(key).copied().unwrap_or(default);
        if !value.is_finite() || value <= 0. {
            return Err(format!("invalid {key}"));
        }
        let (kind, unit) = if key.starts_with('C') {
            ("Capacitor", "farad")
        } else {
            ("Resistor", "ohm")
        };
        f.parts
            .push(json!({"ref":key,"type":kind,"pins":ends,"params":{(unit):value}}));
    }
    if c.changes.get("series_bypass") == Some(&1.) {
        f.bypass_stopper();
    }
    winding(f)?;
    external_return(f)?;
    super::bench_parts::place(f)
}

impl Fixture {
    pub(crate) fn bypass_stopper(&mut self) {
        self.parts.push(
            json!({"ref":"bridge","type":"Resistor","pins":["series","b2"],"params":{"ohm":0.024}}),
        );
    }
}

fn winding(f: &mut Fixture) -> Result<()> {
    // Coil section on the free side of the primary, 2 mm clear of the winding.
    let center = part(f, "Lp")?["induction"]["centerM"].clone();
    let lp = num(f.get("Lp"), "henry");
    let turns = 3.;
    let l = lp * (turns / 63.0_f64).powi(2);
    let start = f.get("winding.primary.0")["route"][0][0]
        .as_f64()
        .ok_or("missing primary winding")?
        - 2.;
    let mm = std::f64::consts::TAU * turns * 5.7;
    f.parts.push(
        json!({"ref":"Lf","type":"Inductor","pins":["tick","tick_g"],
    "params":{"henry":l,"ohm":1.72e-5*mm/(7.*std::f64::consts::PI*0.035*0.035)},
    "induction":{"kind":"winding","turns":turns,"k":0.6,"direction":-1.0}}),
    );
    let loop_pins = part(f, "loopField")?["pins"]
        .as_array_mut()
        .ok_or("missing winding list")?;
    loop_pins.insert(loop_pins.len() - 2, json!("Lf"));
    let y = center[1].as_f64().ok_or("missing winding center")? * 1000.;
    let z = center[2].as_f64().ok_or("missing winding center")? * 1000.;
    let helix: Vec<_> = (0..=48)
        .map(|i| {
            let t = i as f64 / 16.;
            let a = t * std::f64::consts::TAU;
            [start - t * 0.4, y + 5.7 * a.sin(), z + 5.7 * a.cos()]
        })
        .collect();
    f.parts.push(
        json!({"ref":"winding.feedback","type":"Geometry","pins":["tick","tick_g"],
     "params":{"type":"ConductivePath","route":helix,"radius":0.14,"kind":"feedback"}}),
    );
    tube(f, "Lf", &json!(helix), 0.18, 0xb64d29)?;
    for (key, pins, route) in [
        (
            "tick_hot",
            ["tick", "tail"],
            [helix[0], [-35., 22., -27.], [-32., 11., 5.]],
        ),
        (
            "tick_cold",
            ["tick_g", "G18"],
            [helix[48], [-44., 18., -23.], [-35.56, 9., 22.86]],
        ),
    ] {
        tube(
            f,
            key,
            &json!(route),
            0.55,
            if key == "tick_hot" {
                0xbf5628
            } else {
                0x453832
            },
        )?;
        let mm: f64 = route
            .windows(2)
            .map(|q| {
                (0..3)
                    .map(|j| (q[1][j] - q[0][j]).powi(2))
                    .sum::<f64>()
                    .sqrt()
            })
            .sum();
        f.parts
            .push(json!({"ref":key,"type":"Wire","pins":pins,"params":{
                "route":route,"mm":mm,"core_mm":0.29,"jacket_mm":0.55,"epsilon_r":2.6,
                "ohm":0.024+1.72e-5*mm/(std::f64::consts::PI*0.29*0.29),
                "henry":2e-10*mm*((2.*mm/0.29).ln()-0.75)
            }}));
    }
    Ok(())
}

// Effective *external* return. The compensated probe and inner coax ladder
// remain installed. These estimates are shared by all ground lengths.
fn external_return(f: &mut Fixture) -> Result<()> {
    part(f, "probe.shield")?["pins"] = json!(["guard", "shell"]);
    part(f, "C.shield")?["pins"][0] = json!("shell");
    f.parts.push(json!({"ref":"braid","type":"Inductor","pins":["guard","shell"],"params":{"henry":1.1e-6,"ohm":0.15}}));
    f.parts.push(json!({"ref":"usb_return","type":"Inductor","pins":["shell","pc"],"params":{"henry":1.9e-6,"ohm":1.0}}));
    f.parts.push(
        json!({"ref":"pc_coupling","type":"Capacitor","pins":["pc","0"],"params":{"farad":23e-12}}),
    );

    // Only the near-board part of the cable participates in the field mesh.
    let p = -12.;
    let shield = part(f, "probe.shield")?;
    let route = shield["params"]["route"]
        .as_array()
        .ok_or("missing shield geometry")?;
    let start = route.first().ok_or("empty shield geometry")?.clone();
    let end = route.last().ok_or("empty shield geometry")?.clone();
    let route = json!([
        start,
        [0., 62., -14.],
        [p, 46., 15.],
        [p, 42., -55.],
        [-118., 33., -100.],
        [-170., 29., -115.],
        end
    ]);
    shield["params"]["route"] = route.clone();
    f.view["shape"]["coax"] = route;
    Ok(())
}
