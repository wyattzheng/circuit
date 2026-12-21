//! Physical wiring of the S9018 breadboard. All dimensions
//! below are in board-local mm. Neither the wiring nor the view sets a mutual C.
mod probe;
use super::{
    BenchWiring, Configuration, Fixture, Json, Point, Result, json, jumper::points, num, paths,
};
use crate::hardware::{BENCH_SCOPE, BENCH_SUPPLY};
use std::f64::consts::PI;

impl Configuration {
    /// Keep the original measurement profile available for the older sweeps.
    pub fn wired_s9018(spacing_mm: f64, tap: usize) -> Result<Self> {
        super::S9018Bench::Triple.rf_test(spacing_mm, tap)
    }
}

fn coords(p: Point) -> [f64; 3] {
    [p.0, p.1, p.2]
}
fn length(route: &[Point]) -> f64 {
    route.windows(2).map(|p| (p[1] - p[0]).length()).sum()
}
pub(super) fn part<'a>(f: &'a mut Fixture, id: &str) -> Result<&'a mut Json> {
    f.parts
        .iter_mut()
        .find(|p| p["ref"] == id)
        .ok_or_else(|| format!("missing {id}"))
}
pub(super) fn tube(f: &mut Fixture, id: &str, route: &Json, radius: f64, color: u32) -> Result<()> {
    f.view["parts"]
        .as_array_mut()
        .ok_or("missing scene")?
        .push(json!({
            "type":"wire","args":[route,radius,color],"rotation":{},"children":[],
            "userData":{"key":id}
        }));
    Ok(())
}

// Preserve contact resistance at the sockets, scale the copper and its loss
// terms by wire length. Use the straight-wire partial L ratio for length changes.
fn route_wire(p: &mut Json, route: &[Point]) -> Result<()> {
    let mm = length(route);
    let old = num(p, "mm");
    let radius = num(p, "core_mm");
    if !(mm > radius && old > radius && radius > 0.) {
        return Err("invalid wire length".into());
    }
    let scale = mm / old;
    let copper = p["conductor_ohm"].as_f64().unwrap_or_else(|| num(p, "ohm"));
    p["ohm"] = json!(num(p, "ohm") + copper * (scale - 1.));
    p["conductor_ohm"] = json!(copper * scale);
    let inductance = |l: f64| l * ((2. * l / radius).ln() - 0.75);
    p["henry"] = json!(num(p, "henry") * inductance(mm) / inductance(old));
    if let Some(terms) = p["terms"].as_array_mut() {
        for term in terms {
            term[1] = json!(term[1].as_f64().ok_or("invalid copper loss")? * scale)
        }
    }
    p["mm"] = json!(mm);
    p["route"] = json!(route.iter().copied().map(coords).collect::<Vec<_>>());
    Ok(())
}

// Match the original socket before replacing the centreline. The renderer
// receives the same polyline as the lead impedance and field calculations.
fn reroute(f: &mut Fixture, id: &str, route: &[Point], key: &str) -> Result<()> {
    let params = &mut part(f, id)?["params"];
    let start = params["route"][0].clone();
    route_wire(params, route)?;
    let line = params["route"].clone();
    let display = f.view["parts"]
        .as_array_mut()
        .ok_or("missing scene")?
        .iter_mut()
        .find(|o| o["type"] == "tube" && o["args"][0][0] == start)
        .ok_or_else(|| format!("missing lead view for {id}"))?;
    display["type"] = json!("wire");
    display["args"][0] = line;
    display["userData"]["key"] = json!(key);
    Ok(())
}

fn point(p: &Json) -> Result<Point> {
    serde_json::from_value::<[f64; 3]>(p.clone())
        .map(|[x, y, z]| Point(x, y, z))
        .map_err(|e| e.to_string())
}

// Round free cable bends once in the physical path, preserving socket positions.
fn cable(nodes: &[Point]) -> Vec<Point> {
    let mut path = vec![nodes[0]];
    for bend in nodes.windows(3) {
        let p = bend[1];
        let a = bend[0] - p;
        let b = bend[2] - p;
        let cut = 0.4 * a.length().min(b.length()).min(50.);
        for i in 0..=5 {
            let t = i as f64 / 5.;
            path.push(
                p + a * (cut * (1. - t).powi(2) / a.length()) + b * (cut * t * t / b.length()),
            );
        }
    }
    path.push(*nodes.last().unwrap());
    path
}

// Keep the board and both tuned-circuit sockets fixed. Turn just the DP100
// round so its jacks face the board. Cable bends are placement estimates.
fn layout(f: &mut Fixture) -> Result<()> {
    let center = point(&part(f, "Lp")?["induction"]["centerM"])? * 1000.;
    let sockets = point(&f.get("var+")["route"][0])? + point(&f.get("var-")["route"][0])?;
    f.view["antennaPosition"] = json!(coords(center));
    f.view["capacitorPosition"] = json!(coords(sockets * 0.5 - Point(21., -13., 0.)));
    f.view["scopePosition"] = json!(BENCH_SCOPE);

    let old = point(&f.view["power"])?;
    if !f.terminals["power"]["bridge"].is_string() {
        // The cell pack and its leads already share the original socket positions.
        // Remove the adapter graphics inherited from the bench supply.
        let plug = old + Point(-55., 12., 0.);
        let cable = old + Point(-61., 12., 0.);
        f.view["parts"]
            .as_array_mut()
            .ok_or("missing scene")?
            .retain(|o| {
                !((o["type"] == "box"
                    && point(&o["args"][0]).is_ok_and(|p| (p - plug).length() < 1e-6))
                    || (o["type"] == "tube"
                        && point(&o["args"][0][0]).is_ok_and(|p| (p - cable).length() < 1e-6)))
            });
        return Ok(());
    }
    let [x, y, z] = BENCH_SUPPLY;
    let turn = |p: Point| Point(x + (old.0 - p.0), y + p.1 - old.1, z + (old.2 - p.2));
    f.view["power"] = json!(BENCH_SUPPLY);
    f.view["powerYaw"] = json!(PI);
    for (id, group, field) in [
        ("DP.Csw", "params", "location"),
        ("DP.field", "induction", "coilMM"),
    ] {
        let p = &mut part(f, id)?[group][field];
        *p = json!(coords(turn(point(p)?)));
    }
    // Upstream USB connector and visible cable move with the enclosure.
    let mut moved = 0;
    for o in f.view["parts"].as_array_mut().ok_or("missing scene")? {
        if o["type"] == "box"
            && (point(&o["args"][0])? - (old + Point(-55., 12., 0.))).length() < 1e-6
        {
            moved += 1;
            o["args"][0] = json!(coords(turn(point(&o["args"][0])?)));
        } else if o["type"] == "tube"
            && (point(&o["args"][0][0])? - (old + Point(-61., 12., 0.))).length() < 1e-6
        {
            moved += 1;
            o["args"][0] = json!(
                points(&o["args"][0])?
                    .into_iter()
                    .map(turn)
                    .map(coords)
                    .collect::<Vec<_>>()
            );
        }
    }
    if moved != 2 {
        return Err("missing supply USB cable or plug".into());
    }
    let mut previous = vec![];
    for (id, bends) in [
        (
            "feed+",
            &[
                Point(80., 21., 44.),
                Point(36., 20., 63.),
                Point(-45., 14., 63.),
                Point(-86., 25., 36.),
                Point(-87., 29., -16.),
            ][..],
        ),
        (
            "feed-",
            &[
                Point(85., 20., 22.),
                Point(61., 23., 39.),
                Point(18., 15., 45.),
                Point(-50., 16., 41.),
            ][..],
        ),
    ] {
        let original = points(&f.get(id)["route"])?;
        let mut path = vec![turn(original[0])];
        path.extend_from_slice(bends);
        path.push(*original.last().unwrap());
        reroute(f, id, &cable(&path), "supply")?;
        previous.push((id.to_owned(), original));
    }
    paths::shift_loop(f, &previous, "feed")
}

// Fixed sockets and fixed conductor length. Extra slack goes into an arch
// after the parallel section, rather than stretching the copper.
fn secondary(start: Point, end: Point, x: f64, mm: f64) -> Result<Vec<Point>> {
    let a = Point(x, 36., -55.);
    let b = Point(x, 36., 10.);
    let free = mm - (start - a).length() - (a - b).length();
    let chord = end - b;
    if free <= chord.length() {
        return Err("secondary lead cannot reach socket".into());
    }
    let up = Point(0., 1., 0.);
    let normal = up - chord * (up.dot(chord) / chord.dot(chord));
    let apex = (b + end) * 0.5
        + normal * (0.5 * (free * free - chord.dot(chord)).sqrt() / normal.length());
    Ok(vec![start, a, b, apex, end])
}

pub(super) fn place(f: &mut Fixture, wiring: BenchWiring) -> Result<()> {
    let gap = wiring.spacing_mm;
    if !(1.5..=50.).contains(&gap) {
        return Err("引线轴距应在 1.5 到 50 mm 之间".into());
    }
    layout(f)?;
    let origin = *points(&f.get("pin.test.c2")["route"])?
        .last()
        .ok_or("no test point")?;
    let mut sources = json!({"hookPF":"pin.probe", "returnPF":"clip", "shieldPF":"probe.shield"});
    if wiring.extension {
        sources["extensionPF"] = json!("probe.extension");
    }
    if wiring.collector_lead {
        sources["mutualPF"] = json!("test.collector");
    }
    f.terminals["leadMonitors"] = json!({"target":"lead3","sources":sources});
    f.view["bench"]["extension"] = json!(wiring.extension);
    f.view["bench"]["collectorLead"] = json!(wiring.collector_lead);
    let stub = [
        origin,
        Point(origin.0, 36., origin.2),
        Point(origin.0, 36., -5.),
    ]
    .map(coords);
    if wiring.collector_lead {
        f.parts.push(
            json!({"ref":"test.collector","type":"Geometry","pins":["c2"],
        "params":{"type":"ConductivePath","kind":"pin","radius":0.30,"route":stub}}),
        );
        tube(f, "leadSpacing", &json!(stub), 0.30, 0xe27824)?;
    }
    let old = points(&f.get("lead3")["route"])?;
    let hot = secondary(old[0], *old.last().unwrap(), origin.0 - gap, 160.)?;
    reroute(f, "lead3", &hot, "leadSpacing")?;
    f.view["geometry"]["leadSpacing"] = json!({"mm":(stub[1][0]-hot[1].0).abs(),"parallelMM":if wiring.collector_lead {hot[2].2-stub[2][2]} else {0.},"wireMM":length(&hot)});
    paths::shift_loop(f, &[("lead3".into(), old)], "J1")?;
    probe::place(f, wiring.extension)
}

impl Fixture {
    /// Terminate the return at the tuning capacitor frame. Route the same
    /// conductor for the electrical, magnetic and visual calculations.
    pub(crate) fn clip_to_frame(&mut self) -> Result<()> {
        let frame = point(&self.get("var-")["route"][0])?;
        self.route_clip("vac", frame, 0.)
    }

    /// Reuse the same probe, changing only its return. The extension and clip
    /// form one series conductor. Its physical centreline drives both fields.
    pub fn clip_to_detector(&mut self, extra_mm: f64) -> Result<()> {
        if !extra_mm.is_finite() || !(0.0..=600.).contains(&extra_mm) {
            return Err("invalid return extension length".into());
        }
        let node = self.terminals["detector"]["ground"]
            .as_str()
            .ok_or("missing detector return")?
            .to_owned();
        let rail = self
            .parts
            .iter()
            .find(|p| p["params"]["kind"] == "rail" && p["pins"][0] == node)
            .ok_or("missing detector rail")?;
        let contact = point(&rail["contacts"][0]["at"])?;
        self.route_clip(&node, contact, extra_mm)
    }
    fn route_clip(&mut self, node: &str, frame: Point, extra_mm: f64) -> Result<()> {
        let old = points(&self.get("clip")["route"])?;
        let start = *old.first().ok_or("missing return wire")?;
        // Match the jaw-to-cable offset in paths::fixed_loop.
        let end = frame + Point(0., 10., 24.);
        // Keep the original lead at Q2.C. For farther taps allow just
        // enough extra wire to reach the same clip with a small bend.
        let original = self.get("clip")["base_mm"]
            .as_f64()
            .unwrap_or_else(|| length(&old));
        // Undo the previous bend and contact corrections before rerouting.
        let prior = self.get("clip")["extension_mm"]
            .as_f64()
            .unwrap_or_default();
        let mm = original.max((end - start).length() + 5.) + extra_mm;
        self.view["geometry"]["returnLeadMM"] = json!(original);
        self.view["geometry"]["returnExtensionMM"] = json!(extra_mm);
        let route = |height| {
            if extra_mm > 0. {
                // Fold the extension out over the table, clear of the board.
                let spread = (extra_mm * 0.16).min(80.);
                return cable(&[
                    start,
                    start + Point(spread, height * 0.15, height),
                    end + Point(-spread, height * 0.1, height),
                    end,
                ]);
            }
            cable(&[
                start,
                start * 0.67 + end * 0.33 + Point(0., height, 0.),
                start * 0.33 + end * 0.67 + Point(0., height, 0.),
                end,
            ])
        };
        let (mut lo, mut hi) = (0., mm);
        for _ in 0..48 {
            let mid = (lo + hi) * 0.5;
            if length(&route(mid)) < mm {
                lo = mid
            } else {
                hi = mid
            }
        }
        let clip = route(lo);
        if (length(&clip) - mm).abs() > 1e-6 {
            return Err("ground wire cannot reach contact".into());
        }
        let p = part(self, "clip")?;
        p["pins"][1] = json!(node);
        let wire = &mut p["params"];
        wire["base_mm"] = json!(original);
        wire["extension_mm"] = json!(extra_mm);
        if prior > 0. {
            wire["henry"] = json!(num(wire, "henry") - paths::bend_delta_h(&old));
            wire["ohm"] = json!(num(wire, "ohm") - 0.024);
        }
        if extra_mm > 0. || prior > 0. {
            wire["conductor_ohm"] =
                json!(1.72e-5 * num(wire, "mm") / (PI * num(wire, "core_mm").powi(2)));
        }
        route_wire(wire, &clip)?;
        if extra_mm > 0. {
            wire["henry"] = json!(num(wire, "henry") + paths::bend_delta_h(&clip));
            wire["ohm"] = json!(num(wire, "ohm") + 0.024);
        }
        self.view["shape"]["path"] = json!(clip.iter().copied().map(coords).collect::<Vec<_>>());
        self.view["shape"]["end"] = json!(coords(end));
        self.view["shape"]["g"] = json!(coords(frame));
        self.view["shape"]["length"] = json!(mm);
        self.view["geometry"]["probeMM"] = json!(mm);
        paths::shift_loop(self, &[("clip".into(), old)], "clip")?;
        Ok(())
    }
}
