use crate::{fields::Fields, fixture::*};
use circuit_core::{Result, Var};
use circuit_solver::Solver;
use serde_json::json;
use std::f64::consts::TAU;
pub struct Receiver {
    pub solver: Solver,
    pub fixture: Fixture,
    pub cv: f64,
}
pub const CARRIER: f64 = 990000.;
pub fn variable(s: &Solver, name: &str) -> Var {
    let key = Var::voltage(&net(name));
    if key.ground() || s.equations().index.contains_key(&key) {
        key
    } else {
        Var::Current(name.into())
    }
}
pub fn row(s: &Solver, a: &str, b: &str) -> Vec<f64> {
    let mut y = vec![0.; s.state().len()];
    for (name, k) in [(a, 1.), (b, -1.)] {
        let v = variable(s, name);
        if !v.ground() {
            y[s.equations().index[&v]] += k
        }
    }
    y
}
pub fn dot(x: &[f64], y: &[f64]) -> f64 {
    x.iter().zip(y).map(|(a, b)| a * b).sum()
}
fn response(s: &Solver, hz: f64, input: &[f64], output: &[f64]) -> Result<(f64, f64)> {
    let x = s.harmonic(hz, input, false)?;
    let (a, b) = x.split_at(input.len());
    Ok((dot(a, output), dot(b, output)))
}
impl Receiver {
    pub fn new(c: &Configuration) -> Result<Self> {
        Self::assemble(Fixture::load(c)?, c.changes.get("CV").copied())
    }
    pub fn assemble(mut f: Fixture, tuning: Option<f64>) -> Result<Self> {
        if let Some(farad) = tuning {
            f.parts
                .iter_mut()
                .find(|p| p["ref"] == "CV")
                .ok_or("missing tuning capacitor")?["params"]["farad"] = json!(farad);
        }

        let fields = Fields::new(&mut f)?;
        Self::from_fields(f, tuning, &fields)
    }
    pub(crate) fn from_fields(
        mut f: Fixture,
        tuning: Option<f64>,
        fields: &Fields,
    ) -> Result<Self> {
        let build = |f: &Fixture| Solver::compile(&f.circuit(fields)?);
        let mut s = build(&f)?;
        if f.terminals["power"]["bridge"].is_string() {
            let limit = num(f.get("DP.bridge"), "limit");
            let mut volt = num(f.get("DP.bridge"), "setV");
            for (key, target) in [("out", volt), ("sense", limit)] {
                let name = text(&f.terminals["power"], key).to_string();
                let mut prev: Option<(f64, f64)> = None;
                for step in 0..14 {
                    let error = s.value(&variable(&s, &name))? - target;
                    if error.abs() < 1e-11 || key == "sense" && step == 0 && error < 0. {
                        break;
                    }
                    let next = if let Some((v, e)) = prev {
                        volt - error * (volt - v) / (error - e)
                    } else if key == "sense" {
                        volt - 0.1
                    } else {
                        volt - error
                    };
                    if step == 13 || !(4.5..=target.max(6.) + 0.1).contains(&next) {
                        return Err("supply regulation did not converge".into());
                    }
                    prev = Some((volt, error));
                    volt = next;
                    f.parts
                        .iter_mut()
                        .find(|p| p["ref"] == "DP.bridge")
                        .unwrap()["params"]["volt"] = json!(volt);
                    s = build(&f)?
                }
            }
        }
        let cv = if let Some(v) = tuning {
            v * 1e12
        } else {
            let r = row(&s, "van", "vac");
            let (a, b) = response(&s, CARRIER, &r, &r)?;
            let v = (((50. + 1e12 * b / ((a * a + b * b) * TAU * CARRIER)) * 100.).round() / 100.)
                .clamp(22., 365.);
            f.parts.iter_mut().find(|p| p["ref"] == "CV").unwrap()["params"]["farad"] =
                json!(v * 1e-12);
            s = build(&f)?;
            v
        };
        Ok(Self {
            solver: s,
            fixture: f,
            cv,
        })
    }
    pub fn gain(&self) -> Result<f64> {
        let f = &self.fixture;
        let s = &self.solver;
        let d = &s.equations().drives;
        let input = &d["TX.990"];
        let out = match f.terminals.get("detector") {
            Some(d) => row(s, text(d, "input"), text(d, "responseGround")),
            None => row(s, f.probe_node(), "guard"),
        };
        let amp = |hz, source: &[f64], output: &[f64]| -> Result<f64> {
            let (a, b) = response(s, hz, source, output)?;
            Ok(a.hypot(b))
        };
        if d.contains_key("I.mix") {
            let lo = f.get("LO");
            Ok(amp(CARRIER, input, &row(s, "s", "sg"))?
                * num(lo, "peak")
                * num(f.get("I.mix"), "gain")
                * amp(num(lo, "frequency") - CARRIER, &d["I.mix"], &out)?)
        } else {
            amp(CARRIER, input, &out)
        }
    }
}
