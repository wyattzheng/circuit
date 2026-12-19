use crate::finite;
use circuit_core::{Expanded, Result, Stamp, Var};
use std::collections::BTreeMap;

#[derive(Default)]
struct Terms {
    a: Vec<(Var, Var, f64)>,
    e: Vec<(Var, Var, f64)>,
    sources: Vec<(Var, String, f64, f64)>,
}
impl Stamp for Terms {
    fn a(&mut self, r: &Var, c: &Var, x: f64) {
        self.a.push((r.clone(), c.clone(), x));
    }
    fn e(&mut self, r: &Var, c: &Var, x: f64) {
        self.e.push((r.clone(), c.clone(), x));
    }
    fn drive(&mut self, r: &Var, id: &str, k: f64, dc: f64) {
        self.sources.push((r.clone(), id.into(), k, dc));
    }
}

pub(crate) struct System {
    pub a: Vec<f64>,
    pub e: Vec<f64>,
    pub bias: Vec<f64>,
    pub drives: BTreeMap<String, Vec<f64>>,
    index: BTreeMap<Var, usize>,
}
impl System {
    pub fn read(&self, state: &[f64], key: &Var) -> Result<f64> {
        if key.ground() {
            return Ok(0.);
        }
        self.index
            .get(key)
            .map(|&j| state[j])
            .ok_or_else(|| format!("unknown variable {key:?}"))
    }
    pub fn assemble(c: &Expanded) -> Result<Self> {
        let mut t = Terms::default();
        let mut index = BTreeMap::new();
        let mut number = |v: &Var| {
            if !v.ground() {
                let n = index.len();
                index.entry(v.clone()).or_insert(n);
            }
        };
        for part in c.parts() {
            part.model.stamp(&part.id, &part.pins, &mut t)?;
        }
        for (r, c, _) in t.a.iter().chain(&t.e) {
            number(r);
            number(c);
        }
        for (r, ..) in &t.sources {
            number(r);
        }
        let n = index.len();
        let dense = |terms: Vec<(Var, Var, f64)>| -> Result<Vec<f64>> {
            let mut m = vec![0.; n * n];
            for (row, col, x) in terms {
                if !row.ground() && !col.ground() {
                    m[index[&row] * n + index[&col]] += x;
                }
            }
            finite(&m)?;
            Ok(m)
        };
        let mut drives = BTreeMap::new();
        let mut bias = vec![0.; n];
        for (row, id, k, dc) in t.sources {
            finite(&[k, dc])?;
            if !row.ground() {
                let j = index[&row];
                bias[j] += k * dc;
                drives.entry(id).or_insert_with(|| vec![0.; n])[j] += k;
            }
        }
        finite(&bias)?;
        Ok(Self {
            a: dense(t.a)?,
            e: dense(t.e)?,
            bias,
            drives,
            index,
        })
    }
}
