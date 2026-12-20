// Adapt the shared AM fixture to the winding on this workbench. The two coils
// share a core. Copper length scales with turns, core impedance with turns².
fn rewind(f: &mut Fixture, c: &Configuration) -> Result<f64> {
    let lp = num(f.get("Lp"), "henry");
    let ls = f
        .parts
        .iter_mut()
        .find(|p| p["ref"] == "Ls")
        .ok_or("missing secondary")?;
    let obj = ls.as_object_mut().ok_or("secondary element")?;
    let w = &obj["induction"];
    let old = num(w, "turns");
    let n = c.changes.get("secondary_turns").copied().unwrap_or(old);
    let k = c
        .changes
        .get("coupling_k")
        .copied()
        .unwrap_or_else(|| num(w, "k"));
    if !(old > 0. && n >= 1. && n.fract() == 0. && k > 0. && k < 1.) {
        return Err("invalid secondary winding".into());
    }
    obj["induction"]["k"] = json!(k);
    obj["induction"]["turns"] = json!(n);
    let ratio = n / old;
    let wire = &mut obj["params"];
    for field in ["mm", "ohm", "conductor_ohm"] {
        wire[field] = json!(num(wire, field) * ratio);
    }
    // Preserve the turn count for geometry. The measured winding impedances
    // can differ from those of a perfectly uniform core.
    let secondary = c
        .changes
        .get("secondary_h")
        .copied()
        .unwrap_or_else(|| num(wire, "henry") * ratio.powi(2));
    if !secondary.is_finite() || secondary <= 0. {
        return Err("invalid secondary inductance".into());
    }
    wire["henry"] = json!(secondary);
    for term in wire["terms"].as_array_mut().ok_or("winding loss network")? {
        let scale = if term[0].as_f64() == Some(80000.) {
            ratio.powi(2)
        } else {
            ratio
        };
        term[1] = json!(term[1].as_f64().ok_or("missing winding loss")? * scale);
    }
    obj["induction"]["mutual_h"] = json!(k * (lp * secondary).sqrt());
    Ok(ratio)
}
