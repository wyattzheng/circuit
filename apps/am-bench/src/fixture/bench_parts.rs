//! Approximate positions of the four new packages. The winding, cable,
//! feedback wires and clip are drawn from their actual field centrelines.
use super::{Fixture, Json, Result, bench_leads::tube, json};

fn package(parts: &[Json], id: &str, source: &str) -> Result<Json> {
    let mut body = parts
        .iter()
        .find(|o| o["type"] == "group" && o["userData"]["key"] == source)
        .ok_or_else(|| format!("missing {source} body"))?
        .clone();
    body["userData"] = json!({"key":id});
    Ok(body)
}

pub(super) fn place(f: &mut Fixture) -> Result<()> {
    let hot = f.get("tick_hot")["route"][2].clone();
    let parts = f.view["parts"].as_array_mut().ok_or("missing packages")?;
    for (id, a, b, x, y, z, mark) in [
        (
            "Cfb",
            [-27.94, 9., 12.7],
            [-17.78, 9., 5.08],
            -22.86,
            20.,
            6.35,
            "471",
        ),
        (
            "C104",
            [22.86, 9., -22.86],
            [20.32, 9., 22.86],
            24.13,
            16.,
            -1.27,
            "104",
        ),
    ] {
        let mut body = package(parts, id, "C1")?;
        let kids = &mut body["children"];
        for (i, pt) in [a, b].into_iter().enumerate() {
            kids[i]["args"][0] = json!(pt);
            kids[i]["args"][1] = json!([x + if i == 0 { -0.96 } else { 0.96 }, y - 1.14, z]);
        }
        kids[2]["args"][0] = json!([x, y, z]);
        kids[3]["args"][0] = json!([x, y, z + 0.82]);
        kids[3]["args"][3] = json!(mark);
        parts.push(body);
    }
    // Axial bodies along X. Reuse the original ring and lead materials.
    // The floating capacitor leg joins the resistor above the board.
    let a = [12.7, 14., 5.08];
    if let Some(cap) = parts
        .iter_mut()
        .find(|p| p["type"] == "group" && p["userData"]["key"] == "C2")
    {
        cap["children"][1]["args"][0] = json!(a);
    }
    let b = [12.7, 9., 12.7];
    for (id, ends, x, y, z) in [
        ("Rseries", [json!(a), json!(b)], 7.62, 18., 12.7),
        ("Rfb", [hot, json!([-17.78, 9., 7.62])], -22.86, 14., 2.54),
    ] {
        let mut body = package(parts, id, "R1")?;
        let kids = &mut body["children"];
        for (i, pt) in ends.into_iter().enumerate() {
            let sign = if i == 0 { -1. } else { 1. };
            kids[i]["args"][0] = json!([
                pt,
                [x + sign * 4.5, y - 2., z],
                [x + sign * 4., y, z],
                [x + sign * 3.2, y, z]
            ]);
        }
        let mid = (kids[2]["args"][0][2]
            .as_f64()
            .ok_or("missing resistor start")?
            + kids[2]["args"][1][2]
                .as_f64()
                .ok_or("missing resistor end")?)
            / 2.;
        for i in 2..7 {
            for j in 0..2 {
                let offset = kids[i]["args"][j][2]
                    .as_f64()
                    .ok_or("invalid resistor shape")?
                    - mid;
                kids[i]["args"][j] = json!([x + offset, y, z]);
            }
        }
        parts.push(body);
    }
    if f.parts.iter().any(|p| p["ref"] == "bridge") {
        tube(
            f,
            "Rseries",
            &json!([a, [14., 15., 8.], [14., 14., 12.7], b]),
            0.4,
            0xde682f,
        )?;
    }
    Ok(())
}
