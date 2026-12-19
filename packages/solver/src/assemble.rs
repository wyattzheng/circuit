use crate::finite;
use circuit_core::{Block, PortLaw};
use circuit_core::{Expanded, Result, Stamp, Var};
use std::collections::BTreeMap;
use std::rc::Rc;

#[derive(Default)]
struct Terms {
    noise: Vec<(String, Vec<(Var, f64)>, f64)>,
    ports: Vec<Port>,
    a: Vec<(Var, Var, f64)>,
    e: Vec<(Var, Var, f64)>,
    sources: Vec<(Var, String, f64, f64)>,
}
struct Port {
    id: String,
    pairs: Vec<(Var, Var)>,
    model: Rc<dyn PortLaw>,
    initial: Vec<f64>,
}
fn ensure_width(p: &Port) -> Result<()> {
    if p.pairs.is_empty() || p.model.width() != p.pairs.len() {
        return Err(format!("invalid nonlinear port {}", p.id));
    }
    Ok(())
}
impl Stamp for Terms {
    fn law(&mut self, id: &str, pairs: &[(Var, Var)], model: Rc<dyn PortLaw>, initial: &[f64]) {
        self.ports.push(Port {
            id: id.into(),
            pairs: pairs.to_vec(),
            model,
            initial: initial.to_vec(),
        })
    }
    fn noise(&mut self, id: &str, row: &[(Var, f64)], density: f64) {
        self.noise.push((id.into(), row.to_vec(), density))
    }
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

pub struct System {
    pub a: Vec<f64>,
    pub e: Vec<f64>,
    pub bias: Vec<f64>,
    pub drives: BTreeMap<String, Vec<f64>>,
    pub ports: OperatingPoint,
    pub noise: Vec<(String, Vec<f64>)>,
    pub index: BTreeMap<Var, usize>,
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
    pub(crate) fn assemble(c: &Expanded) -> Result<Self> {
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
        for p in &t.ports {
            for (a, b) in &p.pairs {
                number(a);
                number(b);
            }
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
        let mut a = dense(t.a)?;
        let mut e = dense(t.e)?;
        let mut ports = OperatingPoint::default();
        let mut seed = vec![];
        if n == 0 && !t.ports.is_empty() {
            return Err("no active node".into());
        }
        let row = |terms: &[(Var, f64)]| -> Result<Vec<f64>> {
            let mut values = vec![0.; n];
            for (v, x) in terms {
                if !v.ground() {
                    values[*index.get(v).ok_or("unbound port")?] += x;
                }
            }
            finite(&values)?;
            Ok(values)
        };
        t.ports.sort_by_key(|p| p.initial.is_empty());
        for p in &t.ports {
            if !p.initial.is_empty() && p.initial.len() != p.pairs.len() {
                return Err("initial port width mismatch".into());
            }
            for (x, y) in &p.pairs {
                ports.u.extend(row(&[(x.clone(), 1.), (y.clone(), -1.)])?)
            }
            ensure_width(p)?;
            ports.program.push(Block {
                start: ports.u.len() / n - p.pairs.len(),
                model: p.model.clone(),
            });
            seed.extend(&p.initial);
        }
        if !t.ports.is_empty() {
            let mut dc =
                crate::system::operating_point(&a, &e, &bias, &ports.u, &ports.program, &seed)?;
            let w = seed.len();
            let m = ports.u.len() / n;
            a.copy_from_slice(&dc[..n * n]);
            dc.drain(..n * n);
            ports.state = dc.drain(..n).collect();
            let v: Vec<_> = dc.drain(..w).collect();
            let i: Vec<_> = dc.drain(..w).collect();
            ports.bias = dc.drain(..m).collect();
            ports.current = dc.drain(..m).collect();
            ports.jac = dc;
            let mut at = Terms::default();
            let mut k = 0;
            for p in &t.ports {
                let end = k + p.initial.len();
                let part = c.get(&p.id).ok_or("unknown nonlinear instance")?;
                part.model
                    .at_bias(&p.id, &part.pins, &v[k..end], &i[k..end], &mut at)?;
                k = end;
            }
            if !at.a.is_empty() || !at.sources.is_empty() || !at.ports.is_empty() {
                return Err("bias callback may add storage and noise only".into());
            }
            for (r, col, x) in at.e {
                if !r.ground() && !col.ground() {
                    e[index[&r] * n + index[&col]] += x;
                }
            }
            t.noise.extend(at.noise);
        }
        let mut noise = vec![];
        for (id, r, d) in t.noise {
            let mut values = row(&r)?;
            for x in &mut values {
                *x *= d.sqrt()
            }
            finite(&values)?;
            noise.push((id, values));
        }
        Ok(Self {
            a,
            e,
            bias,
            drives,
            index,
            ports,
            noise,
        })
    }
}

#[derive(Default)]
pub struct OperatingPoint {
    pub state: Vec<f64>,
    pub u: Vec<f64>,
    pub program: Vec<Block>,
    pub bias: Vec<f64>,
    pub current: Vec<f64>,
    pub jac: Vec<f64>,
}
