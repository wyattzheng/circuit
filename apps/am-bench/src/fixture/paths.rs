//! Update the fixture's tabulated loop integrals and proximity losses when
//! a lead moves. Electrostatic coupling uses the new path directly in Fields.
use super::{Fixture, Point, Result, json, jumper::points, num, text};
use std::{collections::BTreeMap, f64::consts::PI};
type Routes<'a> = BTreeMap<&'a str, Vec<Point>>;

fn pieces(path: &[Point]) -> Vec<(Point, Point)> {
    let mut parts = vec![];
    for p in path.windows(2) {
        let delta = p[1] - p[0];
        let n = (delta.length() / 3.).ceil() as usize;
        if n == 0 {
            continue;
        }
        let dl = delta * (1. / n as f64);
        for i in 0..n {
            parts.push((p[0] + dl * (i as f64 + 0.5), dl));
        }
    }
    parts
}

// Neumann integral, mm to nH. Same 0.6 mm regularization as the fixed loops.
fn mutual(a: &[(Point, Point)], b: &[(Point, Point)]) -> f64 {
    let mut sum = 0.;
    for &(x, dx) in a {
        for &(y, dy) in b {
            let r = x - y;
            sum += dx.dot(dy) / (r.dot(r) + 0.36).sqrt();
        }
    }
    0.1 * sum
}

// Compare the folded conductor to a straight conductor made from exactly
// the same segments. The singular self terms cancel, leaving the change
// in partial inductance due to the relative positions and directions.
pub(super) fn bend_delta_h(path: &[Point]) -> f64 {
    let folded = pieces(path);
    let mut offset = 0.;
    let straight: Vec<_> = folded
        .iter()
        .map(|(_, dl)| {
            let mm = dl.length();
            let at = Point(offset + 0.5 * mm, 0., 0.);
            offset += mm;
            (at, Point(mm, 0., 0.))
        })
        .collect();
    (mutual(&folded, &folded) - mutual(&straight, &straight)) * 1e-9
}

// The blue lead belongs only to the final detector loop. Its return path
// cancels in the difference, so only the other, fixed loops are required.
fn fixed_loop(routes: &Routes, name: &str) -> Result<Vec<Point>> {
    let mut p = vec![];
    let mut join = |names: &[&str]| {
        for &n in names {
            if let Some(id) = n.strip_prefix('-') {
                p.extend(routes[id].iter().rev().copied());
            } else {
                p.extend_from_slice(&routes[n]);
            }
        }
    };
    match name {
        "Lp" => join(&["-lead0", "lead1", "-var-", "var+"]),
        "J1" => join(&["lead3", "J1", "E1", "-coilGround", "-lead2"]),
        "J2" => join(&["J2", "E2", "-E1"]),
        "J3" if routes.contains_key("E3") => join(&["J3", "E3", "-E2"]),
        "J3" => return Err("detector lead has no third-stage emitter return".into()),
        "clip" => {
            let extension = routes.get("probe.extension").filter(|v| !v.is_empty());
            let tip = extension.map_or(routes["pin.probe"][0], |v| v[0]);
            if let Some(path) = extension {
                p.extend_from_slice(path)
            } else {
                p.push(tip);
            }
            p.extend_from_slice(&routes["clip"]);
            let end = *p.last().unwrap();
            let g = end - Point(0., 10., 24.);
            p.extend([g, Point(g.0, 9., g.2), Point(tip.0, 9., g.2)]);
        }
        "feed" => {
            join(&["feed+"]);
            let a = *p.last().unwrap();
            let b = *routes["feed-"].last().unwrap();
            p.extend([
                Point(a.0, 9., a.2),
                Point(12.7, 9., a.2),
                Point(12.7, 9., b.2),
                Point(b.0, 9., b.2),
            ]);
            p.extend(routes["feed-"].iter().rev().copied());
        }
        _ => return Err(format!("missing return path for {name}")),
    }
    p.push(p[0]);
    Ok(p)
}

// Mean squared transverse magnetic field per ampere along a conductor.
// Sum independent source paths incoherently, keeping each path coherent.
fn exposure2(wire: &[Point], other: &[Point]) -> f64 {
    let mut energy = 0.;
    let mut length = 0.;
    for p in wire.windows(2) {
        let dl = p[1] - p[0];
        let len = dl.length();
        if len == 0. {
            continue;
        }
        let mut h = Point::ZERO;
        for q in other.windows(2) {
            let d = (p[0] + p[1] - q[0] - q[1]) * 0.0005;
            let scale = 0.001 / (4. * PI * (d.dot(d) + 1e-6).powf(1.5));
            h = h + (q[1] - q[0]).cross(d) * scale;
        }
        let v = h.cross(dl);
        energy += v.dot(v) / len;
        length += len;
    }
    energy / length
}

pub(super) fn update(f: &mut Fixture, id: &str, old: &[Point], new: &[Point]) -> Result<()> {
    let routes: Routes = f
        .parts
        .iter()
        .filter(|p| {
            p["params"]["route"]
                .as_array()
                .is_some_and(|r| !r.is_empty())
                && (matches!(text(p, "type"), "RFLead" | "LeadedResistor")
                    || matches!(text(p, "ref"), "pin.probe" | "clip" | "probe.extension"))
        })
        .map(|p| Ok((text(p, "ref"), points(&p["params"]["route"])?)))
        .collect::<Result<_>>()?;
    let loops = f.parts.iter().find(|p| p["ref"] == "loopField").unwrap();
    let indices = loops["induction"]["indices"].as_array().unwrap();
    let mut matrix = loops["induction"]["matrixNH"].clone();
    let names = super::names(&loops["pins"]);
    let pivot = indices[names.iter().position(|&s| s == id).unwrap()]
        .as_u64()
        .unwrap() as usize;
    let (before, after) = (pieces(old), pieces(new));
    let feed = matrix.as_array().unwrap().len() - 1;
    for (index, name) in indices
        .iter()
        .zip(names)
        .map(|(i, n)| (i.as_u64().unwrap() as usize, n))
        .chain([(feed, "feed")])
    {
        if index == pivot {
            continue;
        }
        let path = pieces(&fixed_loop(&routes, name)?);
        let value =
            matrix[pivot][index].as_f64().unwrap() + mutual(&after, &path) - mutual(&before, &path);
        matrix[pivot][index] = json!(value);
        matrix[index][pivot] = json!(value);
    }

    let mut fields = BTreeMap::new();
    for (&key, path) in &routes {
        if key == "pin.probe" {
            continue;
        }
        let p = f.get(key);
        if !p["exposure"].is_number() {
            continue;
        }
        // Probe presets store the new loss terms but not the corresponding
        // H field. Use the actual clip path so its effect is counted once.
        let total = |wire: &[Point]| {
            routes
                .iter()
                .filter(|(k, _)| **k != key && **k != "pin.probe")
                .map(|(_, q)| exposure2(wire, q))
                .sum::<f64>()
        };
        let before = if f.tap == 3 {
            num(p, "exposure").powi(2)
        } else {
            total(path)
        };
        let after = if key == id {
            total(new)
        } else {
            before + exposure2(path, new) - exposure2(path, old)
        };
        fields.insert(key.to_owned(), (before, after));
    }
    for p in &mut f.parts {
        if p["ref"] == "loopField" {
            p["induction"]["matrixNH"] = matrix.take();
            continue;
        }
        let Some(&(previous, h2)) = fields.get(text(p, "ref")) else {
            continue;
        };
        let w = &mut p["params"];
        // Existing copper Foster fits: proximity coefficient of H² at
        // 210 kHz, 1.6 MHz and 9 MHz for the two radii in this fixture.
        let coeff = match num(w, "core_mm") {
            0.29 => [6.7419654560564e-6, 1.0391853399556e-5, 2.7623842080151e-5],
            0.42 => [2.53389653547e-5, 2.0789499384351e-5, 1.008082642702e-4],
            _ => return Err("missing conductor loss fit".into()),
        };
        let delta = num(w, "conductor_ohm") * (h2 - previous);
        for (term, k) in w["terms"].as_array_mut().unwrap().iter_mut().zip(coeff) {
            term[1] = json!(term[1].as_f64().unwrap() + delta * k);
        }
        w["exposure"] = json!(h2.sqrt());
    }
    Ok(())
}

pub(super) fn shift_loop(
    f: &mut Fixture,
    old: &[(String, Vec<Point>)],
    loop_id: &str,
) -> Result<()> {
    let routes: Routes = f
        .parts
        .iter()
        .filter(|p| {
            p["params"]["route"]
                .as_array()
                .is_some_and(|r| !r.is_empty())
                && (matches!(text(p, "type"), "RFLead" | "LeadedResistor")
                    || matches!(text(p, "ref"), "pin.probe" | "clip" | "probe.extension"))
        })
        .map(|p| Ok((text(p, "ref"), points(&p["params"]["route"])?)))
        .collect::<Result<_>>()?;
    let after = pieces(&fixed_loop(&routes, loop_id)?);
    let mut prev = routes.clone();
    for (k, r) in old {
        prev.insert(k, r.clone());
    }
    let before = pieces(&fixed_loop(&prev, loop_id)?);
    let loops = f
        .parts
        .iter()
        .find(|p| p["ref"] == "loopField")
        .ok_or("missing loop field")?;
    let indices = loops["induction"]["indices"].as_array().unwrap();
    let mut matrix = loops["induction"]["matrixNH"].clone();
    let names = super::names(&loops["pins"]);
    let feed = matrix.as_array().unwrap().len() - 1;
    let pivot = if loop_id == "feed" {
        feed
    } else {
        indices[names
            .iter()
            .position(|&s| s == loop_id)
            .ok_or("missing loop")?]
        .as_u64()
        .unwrap() as usize
    };
    for (i, k) in indices
        .iter()
        .zip(names)
        .map(|(i, k)| (i.as_u64().unwrap() as usize, k))
        .chain([(feed, "feed")])
    {
        if i == pivot {
            continue;
        }
        let path = pieces(&fixed_loop(&routes, k)?);
        let h = if pivot == feed {
            // Both conductors and the return are known for this placement.
            mutual(&after, &path)
        } else {
            matrix[pivot][i].as_f64().unwrap() + mutual(&after, &path) - mutual(&before, &path)
        };
        matrix[pivot][i] = json!(h);
        matrix[i][pivot] = json!(h);
    }
    let axial = if loop_id == "feed" {
        // Biot–Savart at the rod centre for the 0.2 mA reference current.
        // mm -> m and T -> pT give 1e-7 * 0.0002 * 1e3 * 1e12.
        let coil = &f
            .parts
            .iter()
            .find(|p| p["ref"] == "Lp")
            .ok_or("missing rod")?["induction"];
        let center = points(&json!([coil["centerM"]]))?[0] * 1000.;
        let (sin, cos) = num(coil, "angleDeg").to_radians().sin_cos();
        let axis = Point(cos, 0., -sin);
        Some(
            after
                .iter()
                .map(|&(p, dl)| {
                    let d = center - p;
                    20000. * dl.cross(d).dot(axis) / d.length().powi(3)
                })
                .sum::<f64>(),
        )
    } else {
        None
    };
    let induction = &mut f
        .parts
        .iter_mut()
        .find(|p| p["ref"] == "loopField")
        .unwrap()["induction"];
    induction["matrixNH"] = matrix;
    if let Some(pt) = axial {
        induction["axialPT"] = json!(pt);
    }
    Ok(())
}
