//! Wiring and winding measurements for the S9018 bench.
use super::*;

impl Configuration {
    /// 63:16 rod, no detector, Q2 collector on the 10× probe.
    pub fn measured_s9018() -> Result<Self> {
        Ok(Self {
            index: 3,
            tap: Some(2),
            changes: serde_json::from_str(include_str!("../../calibration/s9018/bench.json"))
                .map_err(|e| e.to_string())?,
            ..Self::default()
        })
    }
}

pub(super) fn apply(v: &mut Fixture, c: &Configuration) -> Result<()> {
    let wired = c.wiring.is_some();
    if c.index == 3 || wired {
        for (id, b, ground) in [
            ("CB1", "b1", "e1"),
            ("CB2", "b2", "e2"),
            ("CB3", "b3", "e3"),
        ] {
            if let Some(&farad) = c.changes.get(id) {
                if !v
                    .parts
                    .iter()
                    .any(|p| p["type"] == "S9018" && p["pins"][2] == ground)
                {
                    return Err(format!("missing transistor for {id}"));
                }
                if !farad.is_finite() || farad <= 0. {
                    return Err(format!("invalid {id}"));
                }
                v.parts.push(
                    json!({"ref":id,"type":"Capacitor","pins":[b,ground],"params":{"farad":farad}}),
                );
            }
        }
        // Open the Q2-to-Q3 link. Leave the lead on Q2 and Q3 biased.
        if !wired && c.changes.get("cx_open") == Some(&1.) {
            v.parts
                .retain(|p| !matches!(text(p, "ref"), "CX" | "pin.Cin30" | "pin.Cin31"));
            v.view["parts"]
                .as_array_mut()
                .ok_or("missing geometry")?
                .retain(|p| !(p["userData"]["key"] == "CX" && p["type"] == "group"));
        }
        if c.changes.get("unloaded") == Some(&1.) {
            // Disconnect the detector and remove its jumper, including the magnetic path.
            let jumper = jumper::detector_lead(v);
            let field = v
                .parts
                .iter_mut()
                .find(|p| p["ref"] == "loopField")
                .ok_or("no matrix")?;
            let i = field["pins"]
                .as_array()
                .unwrap()
                .iter()
                .position(|p| p == jumper)
                .ok_or("missing detector lead")?;
            field["pins"].as_array_mut().unwrap().remove(i);
            field["induction"]["indices"]
                .as_array_mut()
                .unwrap()
                .remove(i);
            let parts = v.view["parts"].as_array_mut().ok_or("missing parts")?;
            let template = parts
                .iter()
                .find(|p| p["type"] == "group" && p["userData"]["key"] == "C2")
                .ok_or("missing capacitor body")?
                .clone();
            // Drop the former jumper. The measured load has its own circuit.
            let det = parts
                .iter()
                .position(|p| p["userData"]["key"] == "D1")
                .ok_or("no diode")?;
            let last = parts
                .iter()
                .position(|p| p["userData"]["key"] == "C3")
                .ok_or("no detector coupler")?;
            if c.wiring.is_some_and(|w| !w.rf_test) {
                // Reuse the package drawings for the passive load. Lead positions
                // are approximate. Its two capacitors both carry the 471 marking.
                let tip = if c.index == 0 { "@2" } else { "@5" };
                let start = parts
                    .iter()
                    .find(|p| p["userData"]["key"] == tip)
                    .ok_or("missing collector")?["args"][0]
                    .clone();
                parts.drain(det + 6..last);
                parts.retain(|o| o["userData"]["key"] != "@3");
                for o in parts.iter_mut() {
                    match text(&o["userData"], "key") {
                        "C3" => o["children"][0]["args"][0] = start.clone(),
                        "@4" => o["userData"]["title"] = json!("接探头 · 检波输出"),
                        _ => {}
                    }
                }
            } else {
                parts.drain(det..=last);
                parts.retain(|o| o["userData"]["key"] != "@3" && o["userData"]["key"] != "@4");
            }
            for (name, x, z) in [
                ("CB1", -31.75, 10.16),
                ("CB2", 11.43, 10.16),
                ("CB3", 36.83, -12.7),
            ] {
                if !c.changes.contains_key(name) {
                    continue;
                }
                let mut body = template.clone();
                body["userData"]["key"] = json!(name);
                let kids = &mut body["children"];
                for (j, d) in [(0, -1.), (1, 1.)] {
                    kids[j]["args"][0] = json!([x + d * 1.27, 9., z]);
                    kids[j]["args"][1] = json!([x + d * 0.95, 13.86, z]);
                }
                kids[2]["args"][0] = json!([x, 15., z]);
                kids[3]["args"][0] = json!([x, 15., z + 0.82]);
                parts.push(body);
            }
            v.view["geometry"]["jumper"] = Json::Null;
            if c.index == 3 {
                v.terminals["scope"]["labels"][5] = json!("Q3.C");
            }
            v.parts.retain(|p| {
                let id = text(p, "ref");
                id != jumper
                    && !matches!(id, "C3" | "pin.C30" | "pin.C31")
                    && (wired || id != "strip.50a")
            });
        }
    }
    // A signed area projection for the supply pair relative to the
    // tabulated loop. It includes lead orientation, not the DC polarity.
    if let Some(&projection) = c.changes.get("feed_projection") {
        if !(-1.0..=1.0).contains(&projection) {
            return Err("invalid feed projection".into());
        }
        let p = v
            .parts
            .iter_mut()
            .find(|p| p["ref"] == "loopField")
            .ok_or("missing loop field")?;
        p["induction"]["feed_projection"] = json!(projection);
    }
    if let Some(&lp) = c.changes.get("Lp") {
        set_primary(v, lp)?;
    }
    if c.changes.contains_key("gap_mm") {
        place_secondary(v, c)?;
    }
    // This workbench uses the 80 kHz Foster loss term in both ferrite windings.
    // Sweep its resistance as one effective loss parameter. Keep winding
    // ratio, skin losses, inductances and noise generation intact.
    if let Some(&factor) = c.changes.get("ferrite_loss") {
        if !factor.is_finite() || factor <= 0. {
            return Err("invalid loss ratio".into());
        }
        for part in &mut v.parts {
            if part["ref"] != "Lp" && part["ref"] != "Ls" {
                continue;
            }
            let terms = part["params"]["terms"]
                .as_array_mut()
                .ok_or("missing ferrite network")?;
            let pole = terms
                .iter_mut()
                .find(|x| x[0].as_f64() == Some(80000.))
                .ok_or("missing ferrite loss pole")?;
            pole[1] = json!(pole[1].as_f64().ok_or("missing loss value")? * factor);
        }
    }

    Ok(())
}

include!("../../calibration/s9018/winding.rs");
// A common core fixes the winding inductance ratios. Fields::new computes M
// from the updated primary. Leave copper and Foster losses in their own units.
pub(super) fn set_primary(f: &mut Fixture, lp: f64) -> Result<()> {
    let scale = lp / num(f.get("Lp"), "henry");
    if !scale.is_finite() || scale <= 0. {
        return Err("invalid primary inductance".into());
    }
    for p in &mut f.parts {
        match text(p, "ref") {
            "Lp" => p["params"]["henry"] = json!(lp),
            "Ls" | "Lf" => p["params"]["henry"] = json!(num(&p["params"], "henry") * scale),
            _ => {}
        }
    }
    Ok(())
}

// Slide the secondary along the fixed horizontal rod. Keep the same lead
// stock and solder points. The first bend absorbs the displacement.
pub(super) fn place_secondary(f: &mut Fixture, c: &Configuration) -> Result<()> {
    let ratio = rewind(f, c)?;
    let gap = c.changes["gap_mm"];
    if !gap.is_finite() || gap < 0. || gap > 60. {
        return Err("coil gap out of bounds".into());
    }
    let edge = f.get("winding.primary.0")["route"][1][0]
        .as_f64()
        .ok_or("missing primary")?;
    let x = f.get("winding.secondary.0")["route"][0][0]
        .as_f64()
        .ok_or("missing secondary")?;
    let dx = edge + gap - x;
    let width = f.get("winding.secondary.0")["route"][1][0]
        .as_f64()
        .ok_or("secondary end")?
        - x;
    let extension = width * (ratio - 1.);
    let starts = [
        f.get("lead2")["route"][0].clone(),
        f.get("lead3")["route"][0].clone(),
    ];
    let mut moved = Vec::new();
    let translate = |point: &mut Json, fraction: f64, shift: f64| {
        point[0] = json!(point[0].as_f64().unwrap() + shift * fraction);
    };
    for p in &mut f.parts {
        let id = text(p, "ref").to_string();
        if id.starts_with("winding.secondary.") {
            for pt in p["params"]["route"].as_array_mut().unwrap() {
                let shift = dx + (pt[0].as_f64().ok_or("secondary x")? - x) * (ratio - 1.);
                translate(pt, 1., shift);
            }
        } else if id == "lead2" || id == "lead3" {
            let route = &mut p["params"]["route"];
            let shift = if id == "lead3" { dx + extension } else { dx };
            let old = jumper::points(route)?;
            for (i, pt) in route.as_array_mut().unwrap().iter_mut().enumerate() {
                translate(pt, (1. - (i as f64 / 10.).powi(2)).max(0.).powi(2), shift);
            }
            moved.push((id, old));
        }
    }
    for obj in f.view["parts"].as_array_mut().ok_or("missing scene")? {
        if obj["type"] == "tube"
            && let Some(i) = starts.iter().position(|s| *s == obj["args"][0][0])
        {
            let shift = dx + i as f64 * extension;
            translate(&mut obj["args"][0][0], 1., shift);
            translate(&mut obj["args"][0][1], 0.85, shift);
        }
    }
    // Recompute the contribution of both moved wires to the J1 return loop.
    paths::shift_loop(f, &moved, "J1")?;
    f.view["secondaryShiftMM"] = json!(dx);
    Ok(())
}
