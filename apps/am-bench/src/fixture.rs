use circuit_core::{Point, Result};
use circuit_elements::{Contact, Pin, Socket};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
mod jumper;
mod paths;

#[derive(Default)]
pub struct Configuration {
    pub tap: Option<usize>,
    pub index: usize,
    pub open: bool,
    pub cells: bool,
    pub tank: bool,
    pub flip: bool,
    /// Blue lead midpoint to ferrite rod axis, in mm, with both pins seated.
    pub jumper_mm: Option<f64>,
    pub changes: BTreeMap<String, f64>,
}
pub struct Fixture {
    pub tap: usize,
    pub parts: Vec<Json>,
    pub terminals: Json,
    pub view: Json,
}
pub fn num(p: &Json, key: &str) -> f64 {
    p[key].as_f64().unwrap_or_default()
}
pub fn text<'a>(p: &'a Json, key: &str) -> &'a str {
    p[key].as_str().unwrap_or_default()
}
pub fn names(p: &Json) -> Vec<&str> {
    p.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap())
        .collect()
}
pub fn net(s: &str) -> String {
    s.replace('/', ":")
}
pub fn pins(p: &Json) -> Vec<String> {
    names(&p["pins"]).into_iter().map(net).collect()
}
fn data(name: &str) -> Result<Json> {
    let input = match name {
        "0cells" => include_str!("../fixtures/0cells.json"),
        "0dpopen" => include_str!("../fixtures/0dpopen.json"),
        "1cells" => include_str!("../fixtures/1cells.json"),
        "1dp" => include_str!("../fixtures/1dp.json"),
        "1dpopen" => include_str!("../fixtures/1dpopen.json"),
        "2cells" => include_str!("../fixtures/2cells.json"),
        "2cellstank" => include_str!("../fixtures/2cellstank.json"),
        "2dp" => include_str!("../fixtures/2dp.json"),
        "2dpopen" => include_str!("../fixtures/2dpopen.json"),
        "2dptank" => include_str!("../fixtures/2dptank.json"),
        "2dptankopen" => include_str!("../fixtures/2dptankopen.json"),
        "3cells" => include_str!("../fixtures/3cells.json"),
        "3dp" => include_str!("../fixtures/3dp.json"),
        "3dpopen" => include_str!("../fixtures/3dpopen.json"),
        "4cells" => include_str!("../fixtures/4cells.json"),
        "4dp" => include_str!("../fixtures/4dp.json"),
        "4dpopen" => include_str!("../fixtures/4dpopen.json"),
        "5cells" => include_str!("../fixtures/5cells.json"),
        "5cellstank" => include_str!("../fixtures/5cellstank.json"),
        "5dp" => include_str!("../fixtures/5dp.json"),
        "5dpopen" => include_str!("../fixtures/5dpopen.json"),
        "5dptank" => include_str!("../fixtures/5dptank.json"),
        "5dptankopen" => include_str!("../fixtures/5dptankopen.json"),
        "base" => include_str!("../fixtures/base.json"),
        _ => return Err(format!("unknown wiring {name}")),
    };
    serde_json::from_str(input).map_err(|e| e.to_string())
}
impl Fixture {
    fn patch(&mut self, name: &str) -> Result<()> {
        let mut delta = data(name)?;
        let mut map = BTreeMap::new();
        for part in self
            .parts
            .drain(..)
            .chain(delta["parts"].as_array_mut().unwrap().drain(..))
        {
            map.insert(text(&part, "ref").to_string(), part);
        }
        self.parts = names(&delta["order"])
            .into_iter()
            .map(|k| map.remove(k).ok_or_else(|| format!("missing {k}")))
            .collect::<Result<_>>()?;
        self.terminals = delta["terms"].take();
        if !delta["view"].is_null() {
            self.view = delta["view"].take()
        }
        Ok(())
    }
    pub fn load(c: &Configuration) -> Result<Self> {
        let mut base = data("base")?;
        let mut v = Self {
            tap: c.tap.unwrap_or(3),
            parts: base["parts"]
                .take()
                .as_array_mut()
                .unwrap()
                .drain(..)
                .collect(),
            terminals: base["terms"].take(),
            view: base["view"].take(),
        };
        let can = if c.tank && c.index % 3 == 2 {
            "tank"
        } else {
            ""
        };
        let id = format!("{}dp{can}", c.index);
        if c.index != 0 {
            v.patch(&id)?
        }
        if c.open {
            v.patch(&(id + "open"))?
        }
        if c.cells {
            let d = data(&format!("{}cells{can}", c.index))?;
            let order = names(&d["order"]);
            let mut list: Vec<_> = v
                .parts
                .drain(..)
                .filter(|p| order.contains(&text(p, "ref")))
                .collect();
            for p in d["parts"].as_array().unwrap() {
                list.retain(|x| x["ref"] != p["ref"]);
                list.push(p.clone())
            }
            list.sort_by_key(|p| order.iter().position(|x| *x == text(p, "ref")));
            v.parts = list;
            v.terminals = d["terms"].clone();
        }
        for p in &mut v.parts {
            let key = text(p, "ref").to_string();
            if let Some(&x) = c.changes.get(&key) {
                if !(x > 0. && x.is_finite()) {
                    return Err(format!("invalid {key}"));
                }
                if p["contacts"][0]["series"].is_object() && p["type"] == "Resistor" {
                    p["contacts"][0]["series"]["ohm"] = json!(x)
                }
                let field = match text(p, "type") {
                    "VariableCapacitor" | "Capacitor" => "farad",
                    "LeadedResistor" | "Resistor" => "ohm",
                    "S9018" => "hfe",
                    _ => return Err(format!("unsupported {key}")),
                };
                let loss = if field == "ohm" {
                    p["contacts"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|c| num(c, "ohm"))
                        .sum()
                } else {
                    0.
                };
                p["params"][field] = json!(x + loss)
            }
            if c.flip && key == "Lf" {
                p["induction"]["direction"] = json!(-num(&p["induction"], "direction"))
            }
        }
        if v.tap != 3 {
            let poses: Json = serde_json::from_str(include_str!("../fixtures/probes.json"))
                .map_err(|e| e.to_string())?;
            let pose = &poses[format!("{}-{}", if c.index >= 3 { 3 } else { 0 }, v.tap)];
            if pose.is_null() {
                return Err("probe position not available".into());
            }
            v.view["shape"] = pose["shape"].clone();
            v.view["geometry"]["tap"] = json!(v.tap);
            for change in pose["parts"].as_array().unwrap() {
                let key = text(change, "ref");
                if let Some(part) = v.parts.iter_mut().find(|p| p["ref"] == key) {
                    if key == "loopField" {
                        let old = &mut part["induction"]["matrixNH"];
                        let source = &change["induction"]["matrixNH"];
                        let clip = source.as_array().unwrap().len() - 2;
                        for j in 0..clip + 2 {
                            old[clip][j] = source[clip][j].clone();
                            old[j][clip] = source[j][clip].clone();
                        }
                    } else if matches!(key, "clip" | "pin.probe" | "R.probe" | "C.comp" | "C.tip") {
                        *part = change.clone()
                    } else if !c.open {
                        part["params"]["terms"] = change["params"]["terms"].clone()
                    }
                }
            }
        }
        v.contacts()?;
        if !c.open {
            jumper::place(&mut v, c.jumper_mm)?;
        }
        Ok(v)
    }
    pub fn contacts(&mut self) -> Result<()> {
        let mut sockets = vec![];
        for part in &self.parts {
            for c in part["contacts"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|x| x["kind"] == "socket")
            {
                let port = num(c, "port") as usize;
                sockets.push((c.clone(), part["pins"][port].clone()));
            }
        }
        let mut used = std::collections::BTreeSet::new();
        for part in &mut self.parts {
            let mut loss = None;
            for c in part["contacts"]
                .clone()
                .as_array()
                .into_iter()
                .flatten()
                .filter(|x| x["kind"] == "pin")
            {
                let pin = num(c, "port") as usize;
                let position = |i: usize| c["at"][i].as_f64().unwrap();
                if c["series"].is_object() {
                    loss.get_or_insert(0.);
                }
                let mut hit = None;
                for (s, node) in &sockets {
                    if s["family"] != c["family"] {
                        continue;
                    }
                    let delta = |i| position(i) - s["at"][i].as_f64().unwrap();
                    let socket = Socket {
                        ohms: num(s, "ohm"),
                        ..Default::default()
                    };
                    let tip = Pin {
                        ohms: num(c, "ohm"),
                        film: num(c, "film"),
                    };
                    let Some(ohms) =
                        Contact::fit(Point(delta(0), delta(1), delta(2)), &tip, &socket)?
                    else {
                        continue;
                    };
                    if hit.is_some()
                        || !used.insert(format!("{}{}", text(s, "family"), text(s, "hole")))
                    {
                        return Err(format!("conflicting pin {}", part["ref"]));
                    }
                    hit = Some(node.clone());
                    if let Some(x) = loss.as_mut() {
                        *x += ohms
                    }
                }
                part["pins"][pin] =
                    hit.unwrap_or_else(|| json!(format!("open.{}.{pin}", text(part, "ref"))));
            }
            if let Some(r) = loss {
                let base = num(&part["contacts"][0]["series"], "ohm");
                part["params"]["ohm"] = json!(base + r)
            }
        }
        for (s, node) in &sockets {
            if !s["insulation"].is_object() || used.contains(text(s, "hole")) {
                continue;
            }
            let other = sockets
                .iter()
                .find(|x| x.0["hole"] == s["insulation"]["returnHole"])
                .ok_or("floating insulation")?;
            self.parts.push(json!({"ref":format!("Insulation.{}",text(s,"hole")),"type":"Resistor","pins":[node,other.1],"params":{"ohm":s["insulation"]["ohm"]}}));
        }
        Ok(())
    }
    pub fn get(&self, name: &str) -> &Json {
        &self.parts.iter().find(|p| p["ref"] == name).unwrap()["params"]
    }
}
