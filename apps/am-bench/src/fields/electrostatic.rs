//! Line-charge Galerkin discretisation. Distances in mm, capacitances in pF.
use super::*;
use circuit_solver::{Lu, cholesky};
use serde_json::Value;
type V = [f64; 3];
const K: f64 = 8.98755179;
fn xyz(v: &Value) -> V {
    std::array::from_fn(|i| v[i].as_f64().unwrap())
}
fn norm2(a: V, b: V) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}
struct Body {
    key: String,
    pins: Vec<String>,
    kind: String,
    route: Vec<V>,
    radius: f64,
    center: V,
    size: Option<V>,
    trans: f64,
}
struct Panel {
    x: V,
    sigma: f64,
    owner: usize,
    len: f64,
    points: Vec<(V, f64)>,
}
fn line(p: &[V], r: f64, step: f64, owner: usize, out: &mut Vec<Panel>) -> Result<()> {
    let mut l = vec![0.];
    let mut points = vec![p[0]];
    for &x in &p[1..] {
        let d = norm2(*points.last().unwrap(), x).sqrt();
        if d > 1e-10 {
            points.push(x);
            l.push(l.last().unwrap() + d)
        }
    }
    let length = *l.last().unwrap();
    let n = (length / step).ceil().max(2.) as usize;
    if !(r > 0. && length > 0.) || n + out.len() > 5400 {
        return Err("invalid field mesh".into());
    }
    let edge = |j: usize| {
        let x = j as f64;
        let n = n as f64;
        length / n * (x - 0.8 * n * (2. * PI * x / n).sin() / (2. * PI))
    };
    let sample = |d: f64| -> V {
        let j = l.partition_point(|x| *x < d).clamp(1, l.len() - 1);
        let t = (d - l[j - 1]) / (l[j] - l[j - 1]);
        std::array::from_fn(|k| points[j - 1][k] + (points[j][k] - points[j - 1][k]) * t)
    };
    for i in 0..n {
        let start = edge(i);
        let len = edge(i + 1) - start;
        let x = sample(start + len / 2.);
        let m = (len / (2. * r)).ceil().max(2.) as usize;
        if m > 4096 || x[1] <= 0. {
            return Err("field panel outside domain".into());
        }
        let mut pts = Vec::with_capacity(3 * m);
        for j in 0..m {
            for (t, w) in [
                (0.1127016653792583, 5. / 18.),
                (0.5, 4. / 9.),
                (0.8872983346207417, 5. / 18.),
            ] {
                pts.push((
                    sample(start + (j as f64 + t) / m as f64 * len),
                    w / m as f64,
                ))
            }
        }
        out.push(Panel {
            x,
            sigma: r * 0.75,
            owner,
            len,
            points: pts,
        })
    }
    Ok(())
}
impl Body {
    fn mesh(&self, i: usize, out: &mut Vec<Panel>) -> Result<()> {
        let step = if self.kind == "external" { 6.6 } else { 2.2 };
        let Some(d) = self.size else {
            return line(&self.route, self.radius, step, i, out);
        };
        let mut order = [0, 1, 2];
        order.sort_by(|&a, &b| d[b].total_cmp(&d[a]));
        let [u, v, w] = order;
        let m = (d[v] / (2. * d[w]).max(2.)).ceil().max(1.) as usize;
        for j in 0..m {
            let mut c = self.center;
            c[v] += ((j as f64 + 0.5) / m as f64 - 0.5) * d[v];
            let p = [-1., 1.].map(|s| {
                let mut x = c;
                x[u] += s * d[u] / 2.;
                x
            });
            line(&p, (d[w] + d[v] / m as f64) / 4., step, i, out)?
        }
        Ok(())
    }
    fn fractions(&self, plane: &Value) -> [f64; 11] {
        let mut w = [0.; 11];
        let d = num(plane, "depth");
        if d == 0. {
            w[0] = 1.;
            return w;
        }
        let h = self.route.iter().map(|p| p[1]).sum::<f64>() / self.route.len() as f64;
        let er = num(plane, "er");
        let fraction = if er > 1. {
            (er - 1.) / (er + 1.) * d / (d + h)
        } else {
            1.
        };
        let tent = |x: f64, j: usize| (1. - (x.clamp(-1., 1.) - j as f64 + 1.).abs()).max(0.);
        let mut total = 0.;
        for pair in self.route.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let len = norm2(a, b).sqrt();
            total += len;
            for (j, x) in w[..9].iter_mut().enumerate() {
                *x += len
                    * tent((a[0] + b[0]) / (2. * num(plane, "step")), j % 3)
                    * tent((a[2] + b[2]) / 220., j / 3)
            }
        }
        for x in &mut w[..9] {
            *x *= fraction / total
        }
        w[10] = 1. - fraction;
        w
    }
}
fn plastic(c: &mut [f64], b: &[Body], v: &Value) {
    let n = b.len();
    let lo = xyz(&v["lower"]);
    let hi = xyz(&v["upper"]);
    let mut boxes = vec![];
    for (i, a) in b.iter().enumerate() {
        if let Some(d) = a.size {
            let lower: V = std::array::from_fn(|k| a.center[k] - d[k] / 2.);
            let upper: V = std::array::from_fn(|k| a.center[k] + d[k] / 2.);
            if (0..3).all(|k| lo[k] <= lower[k] && upper[k] <= hi[k]) {
                boxes.push((i, lower, upper))
            }
        }
    }
    for &(i, a, z) in &boxes {
        for &(j, u, w) in &boxes {
            if i >= j {
                continue;
            }
            let l: V = std::array::from_fn(|k| a[k].max(u[k]));
            let h: V = std::array::from_fn(|k| z[k].min(w[k]));
            let Some(k) = (0..3).find(|&t| l[t] >= h[t]) else {
                continue;
            };
            let gap = l[k] - h[k];
            let r = (k + 1) % 3;
            let s = (k + 2) % 3;
            if !(1e-6..=10.).contains(&gap) || h[r] <= l[r] || h[s] <= l[s] {
                continue;
            }
            if boxes.iter().any(|&(t, p, q)| {
                t != i
                    && t != j
                    && p[k] >= h[k] - 1e-8
                    && q[k] <= l[k] + 1e-8
                    && [r, s]
                        .iter()
                        .all(|&x| (p[x]..=q[x]).contains(&((l[x] + h[x]) / 2.)))
            }) {
                continue;
            }
            let cap =
                (num(v, "epsilon") - 1.) * (h[r] - l[r]) * (h[s] - l[s]) / (gap * 4. * PI * K);
            c[i * n + i] += cap;
            c[j * n + j] += cap;
            c[i * n + j] -= cap;
            c[j * n + i] -= cap;
        }
    }
}
fn potential(a: &Panel, b: &Panel, same: bool, images: &[(f64, f64)]) -> f64 {
    let rr = norm2(a.x, b.x);
    let mut v = 0.;
    if rr < 16. * (a.len + b.len).powi(2) {
        let s = (2. * (a.sigma * a.sigma + b.sigma * b.sigma)).sqrt();
        for &(u, x) in &a.points {
            for &(w, y) in &b.points {
                let r = norm2(u, w).sqrt();
                v += x
                    * y
                    * if r > 1e-12 {
                        if r > 6. * s {
                            1. / r
                        } else {
                            libm::erf(r / s) / r
                        }
                    } else {
                        2. / (PI.sqrt() * s)
                    }
            }
        }
    } else {
        v = 1. / rr.sqrt()
    }
    if same {
        v += (2. * 1.5f64.ln() - 0.5772156649015329) / a.len
    }
    for &(g, d) in images {
        v += g / (rr + 4. * a.x[1] * b.x[1] + d * (2. * (a.x[1] + b.x[1]) + d)).sqrt()
    }
    K * v
}
pub(super) fn solve(f: &Fixture, mut observe: impl FnMut(&str, &str, f64)) -> Result<Coupling> {
    let mut paths = vec![];
    let mut boxes = vec![];
    let mut patch = vec![];
    let mut volumes = vec![];
    let table = f
        .parts
        .iter()
        .find(|p| p["type"] == "Table")
        .ok_or("missing ground surface")?;
    let plane = &table["params"];
    for item in &f.parts {
        let p = &item["params"];
        let mut body = Body {
            key: text(item, "ref").into(),
            pins: pins(item),
            kind: text(p, "kind").into(),
            route: vec![],
            radius: num(p, "radius"),
            center: [0.; 3],
            size: None,
            trans: p["transmission"].as_f64().unwrap_or(1.),
        };
        if p["type"] == "DielectricVolume" {
            volumes.push(p);
            continue;
        }
        if item["type"] == "SwitchPatch" && body.trans > 0. {
            let d = num(p, "area").sqrt();
            body.center = xyz(&p["location"]);
            body.size = Some([d, 0.08, d]);
            body.kind = "patch".into();
            body.pins.truncate(1);
            patch.push(body)
        } else if p["type"] == "ConductiveSurface" {
            let c = xyz(&p["center"]);
            let d = xyz(&p["size"]);
            body.center = c;
            body.size = Some(d);
            body.route = [-1., 1.]
                .map(|s| std::array::from_fn(|k| c[k] + s * d[k] / 2.))
                .to_vec();
            boxes.push(body)
        } else if let Some(route) = p["route"].as_array().filter(|v| !v.is_empty()) {
            if num(p, "core_mm") > 0. {
                body.kind = "wire".into();
                let jacket = num(p, "jacket_mm");
                body.radius = jacket * (num(p, "core_mm") / jacket).powf(1. / num(p, "epsilon_r"))
            } else if p["type"] != "ConductivePath" {
                continue;
            }
            body.route = route.iter().map(xyz).collect();
            paths.push(body)
        }
    }
    let mut bodies = paths;
    bodies.extend(boxes);
    bodies.extend(patch);
    let mut mesh = vec![];
    for (i, b) in bodies.iter().enumerate() {
        b.mesh(i, &mut mesh)?
    }
    let er = num(plane, "er");
    let depth = num(plane, "depth");
    let mut images = vec![(-1., 0.)];
    if er > 1. && depth > 0. {
        let g = (er - 1.) / (er + 1.);
        images[0].0 = -g;
        for j in 1..=12 {
            images.push((g.powi(2 * j - 1) * (1. - g * g), 2. * j as f64 * depth))
        }
    }
    let n = mesh.len();
    let h = bodies.len();
    let mut p = vec![0.; n * n];
    let mut q = vec![0.; n * h];
    for (i, a) in mesh.iter().enumerate() {
        q[i * h + a.owner] = 1.;
        for (j, b) in mesh[..=i].iter().enumerate() {
            p[i * n + j] = potential(a, b, i == j, &images)
        }
    }
    let q = cholesky(&p, &q, n as u32)?;
    let mut c = vec![0.; h * h];
    for (i, a) in mesh.iter().enumerate() {
        for j in 0..h {
            c[a.owner * h + j] += q[i * h + j]
        }
    }
    for i in 0..h {
        for j in 0..i {
            let u = (c[i * h + j] + c[j * h + i]) / 2.;
            c[i * h + j] = u;
            c[j * h + i] = u
        }
    }
    for v in volumes {
        plastic(&mut c, &bodies, v)
    }
    let (active, floating): (Vec<_>, Vec<_>) = (0..h).partition(|&i| !bodies[i].pins.is_empty());
    let mut red = vec![0.; h * h];
    let factor = if floating.is_empty() {
        None
    } else {
        Some(Lu::new(
            floating
                .iter()
                .flat_map(|&i| floating.iter().map(|&j| c[i * h + j]).collect::<Vec<_>>())
                .collect(),
            floating.len(),
        )?)
    };
    let mut neutral = 0f64;
    for &j in &active {
        let mut v: Vec<_> = floating.iter().map(|&i| -c[i * h + j]).collect();
        if let Some(lu) = &factor {
            lu.apply(&mut v)
        }
        for i in 0..h {
            red[i * h + j] = c[i * h + j]
                + floating
                    .iter()
                    .zip(&v)
                    .map(|(&k, &x)| c[i * h + k] * x)
                    .sum::<f64>()
        }
        for &i in &floating {
            neutral = neutral.max(red[i * h + j].abs())
        }
    }
    let mut grouped = std::collections::BTreeMap::new();
    let mut emit = |a: &Body, id: &str, targets: &[String], pf: f64| {
        if pf <= 0. {
            return;
        }
        let unit = pf * 1e-12 / (a.pins.len() * targets.len()) as f64;
        for u in &a.pins {
            for v in targets {
                if u != v {
                    let (total, sources) = grouped
                        .entry((u.clone(), v.clone()))
                        .or_insert((0., std::collections::BTreeSet::new()));
                    *total += unit;
                    sources.insert(a.key.clone());
                    sources.insert(id.to_string());
                }
            }
        }
    };
    let ground = pins(table);
    let (mut error, mut norm) = (0., 0.);
    for &i in &active {
        let a = &bodies[i];
        let common = active.iter().map(|&j| red[i * h + j]).sum::<f64>().max(0.);
        let mut diag = common;
        for &j in &active {
            let x = red[i * h + j];
            norm += x * x;
            if i == j {
                continue;
            }
            let pair = (-(x + red[j * h + i]) / 2.).max(0.);
            diag += pair;
            error += (pair + x).powi(2);
            if j > i {
                continue;
            }
            let b = &bodies[j];
            if [a, b]
                .iter()
                .all(|x| matches!(x.kind.as_str(), "primary" | "secondary"))
                || a.kind == b.kind
                    && (a.kind == "feedback"
                        || a.kind == "rail" && (a.center[2] - b.center[2]).abs() < 1e-9)
            {
                continue;
            }
            // Report each physical pair once, before sharing its charge among terminals.
            let pf = pair * a.trans * b.trans;
            observe(&a.key, &b.key, pf);
            emit(a, &b.key, &b.pins, pf)
        }
        error += (diag - red[i * h + i]).powi(2);
        if !matches!(a.kind.as_str(), "patch" | "external") {
            for (pin, weight) in ground.iter().zip(a.fractions(plane)) {
                emit(
                    a,
                    text(table, "ref"),
                    std::slice::from_ref(pin),
                    common * weight,
                )
            }
        }
    }
    if neutral > 1e-7 || (error / norm).sqrt() > 0.1 {
        return Err("field projection failed".into());
    }
    Ok(Coupling {
        magnetic: false,
        edges: grouped
            .into_iter()
            .map(|((a, b), (x, ids))| (a, b, x, ids.into_iter().collect()))
            .collect(),
    })
}
