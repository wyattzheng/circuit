use crate::fixture::*;
use circuit_core::{Circuit, Generated, Instance, Interaction, Result, Var};
use circuit_elements::{Capacitor, MutualInductance, ParasiticCapacitor};
use serde_json::json;
use std::f64::consts::PI;
use std::rc::Rc;
mod electrostatic;
#[derive(Clone)]
pub struct Fields {
    electric: Coupling,
    magnetic: Coupling,
}
#[derive(Clone)]
struct Coupling {
    magnetic: bool,
    edges: Vec<(String, String, f64, Vec<String>)>,
}
impl Interaction for Coupling {
    fn name(&self) -> &'static str {
        if self.magnetic {
            "Induction"
        } else {
            "Electrostatics"
        }
    }
    fn expand(&self, _: &[Instance]) -> Result<Vec<Generated>> {
        Ok(self
            .edges
            .iter()
            .enumerate()
            .map(|(k, (a, b, x, src))| {
                let var = if self.magnetic {
                    Var::Current
                } else {
                    Var::Voltage
                };
                Generated {
                    key: k.to_string(),
                    model: if self.magnetic {
                        Rc::new(MutualInductance(*x))
                    } else {
                        Rc::new(ParasiticCapacitor {
                            capacitor: Capacitor(*x),
                            origin: "3D",
                        })
                    },
                    pins: vec![var(a.clone()), var(b.clone())],
                    participants: src.clone(),
                }
            })
            .collect())
    }
}
impl Fields {
    pub fn register(&self, c: &mut Circuit) -> Result<()> {
        c.register(self.magnetic.clone())?;
        c.register(self.electric.clone())
    }
    pub fn new(f: &mut Fixture) -> Result<Self> {
        let mut magnetic = Coupling {
            magnetic: true,
            edges: vec![],
        };
        let mut link = |a: &str, b: &str, h: f64| {
            magnetic
                .edges
                .push((a.into(), b.into(), h, vec![a.into(), b.into()]))
        };
        let mut weights = std::collections::BTreeMap::new();
        let find = |id: &str| f.parts.iter().find(|p| p["ref"] == id).unwrap();
        let root = &find("Lp")["induction"];
        let turns = num(root, "turns");
        let area = turns * PI * num(root, "radiusM").powi(2);
        let loops = find("loopField");
        let names = pins(loops);
        let g = &loops["induction"];
        let matrix = g["matrixNH"].as_array().unwrap();
        let mut ids: Vec<usize> = g["indices"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i.as_u64().unwrap() as usize)
            .collect();
        let count = ids.len();
        ids.push(matrix.len() - 1);
        let m = |i: usize, j: usize| matrix[ids[i]][ids[j]].as_f64().unwrap() * 1e-9;
        let length = names.len() - 2;
        let mut windings: Vec<(&str, f64)> = vec![];
        for k in std::iter::once(0).chain(count..length) {
            let name = &names[k];
            let w = &find(name)["induction"];
            let direction = w["direction"].as_f64().unwrap_or(1.);
            let weight = w["external"].as_f64().unwrap_or_else(|| num(w, "k")) * num(w, "turns")
                / turns
                * direction;
            for (a, y) in &windings {
                let h = w["mutual_h"]
                    .as_f64()
                    .map(|m| m * direction)
                    .unwrap_or_else(|| num(f.get("Lp"), "henry") * y * weight);
                link(a, name, h)
            }
            weights.insert(name.clone(), weight);
            windings.push((name.as_str(), weight));
        }
        let mut adjustments = vec![];
        for i in 1..count {
            let jumper = |j: usize| find(&names[j])["induction"]["kind"] == "jumper";
            if jumper(i) {
                let bound = 1.15
                    * (0..count)
                        .filter(|j| *j == 0 || jumper(*j))
                        .map(|j| m(i, j).abs())
                        .sum::<f64>();
                adjustments.push((
                    names[i].clone(),
                    bound.max(num(&find(&names[i])["induction"], "selfH")),
                ));
            }
            for j in 0..i {
                link(&names[i], &names[j], m(i, j))
            }
        }
        if g["differential"] == true {
            for i in 0..length {
                let core = weights.get(&names[i]).copied().unwrap_or_default()
                    * num(g, "axialPT")
                    * 1e-12
                    * area
                    / 0.0002;
                let h = if i < count { m(i, count) + core } else { core };
                let h = h * g["feed_projection"].as_f64().unwrap_or(1.);
                for j in 0..2 {
                    link(
                        &names[length + j],
                        &names[i],
                        if j == 0 { h / 2. } else { -h / 2. },
                    )
                }
            }
        }
        let angle = num(root, "angleDeg").to_radians();
        for part in &f.parts {
            let u = &part["induction"];
            if u["kind"] == "pair" && u["side"] == 0 {
                let b = f
                    .parts
                    .iter()
                    .find(|b| b["induction"]["name"] == u["name"] && b["induction"]["side"] == 1)
                    .ok_or("incomplete magnetic pair")?;
                link(
                    text(part, "ref"),
                    text(b, "ref"),
                    num(u, "k")
                        * (num(&part["params"], "henry") * num(&b["params"], "henry")).sqrt(),
                )
            }
            if u["kind"] == "dipole" {
                let d: [f64; 3] = std::array::from_fn(|i| {
                    root["centerM"][i].as_f64().unwrap() - u["coilMM"][i].as_f64().unwrap() * 0.001
                });
                let r = d.iter().map(|x| x * x).sum::<f64>().sqrt();
                let projection = (d[0] * angle.cos() - d[2] * angle.sin()) / r;
                let h = 1e-7
                    * num(u, "leakage")
                    * num(u, "turns")
                    * PI
                    * (num(u, "radiusMM") * 0.001).powi(2)
                    * area
                    * (3. * projection * d[1] / r)
                    / r.powi(3);
                let p = pins(part);
                for k in &p[1..] {
                    link(&p[0], k, h * weights[k])
                }
            }
        }
        for part in &mut f.parts {
            for (name, h) in &adjustments {
                if part["ref"] == *name {
                    part["params"]["henry"] = json!(h)
                }
            }
            let mode = text(&part["induction"], "kind");
            if matches!(mode, "station" | "sky" | "induced") {
                let v: Vec<_> = pins(part)
                    .iter()
                    .map(|k| weights[k] * if mode == "station" { angle.cos() } else { 1. })
                    .collect();
                if mode == "induced" {
                    part["params"]["scale"] = json!(-v[0])
                } else {
                    part["params"]["weights"] = json!(v)
                }
            }
        }
        // Passive observations of physical pairs before terminal allocation.
        // Registering a readout never creates an extra capacitance.
        let monitors = &f.terminals["leadMonitors"];
        let target = monitors["target"].as_str();
        let sources = monitors["sources"].as_object();
        let mut measurements = std::collections::BTreeMap::new();
        let electric = electrostatic::solve(f, |a, b, pf| {
            if Some(a) == target {
                measurements.insert(b.to_owned(), pf);
            } else if Some(b) == target {
                measurements.insert(a.to_owned(), pf);
            }
        })?;
        if let Some(sources) = sources {
            for (key, id) in sources {
                let id = id.as_str().ok_or("invalid field monitor")?;
                let value = measurements
                    .get(id)
                    .ok_or_else(|| format!("field monitor missing {id}"))?;
                f.view["geometry"]["leadSpacing"][key] = json!(value);
            }
        }
        Ok(Self { magnetic, electric })
    }
}

#[cfg(test)]
#[path = "../calibration/s9018/feedback/experiment.rs"]
mod feedback;

#[cfg(test)]
#[path = "../calibration/s9018/return/experiment.rs"]
mod probe_return;
