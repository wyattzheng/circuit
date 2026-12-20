//! Rigidly tilt the installed detector jumper about the two socket mouths.
//! The electrical centreline and the display spline undergo the same rotation.
use super::{Fixture, Json, Point, Result, json, num, paths, text};
use std::f64::consts::FRAC_PI_4;

pub(super) fn points(data: &Json) -> Result<Vec<Point>> {
    serde_json::from_value::<Vec<[f64; 3]>>(data.clone())
        .map(|v| v.into_iter().map(|[x, y, z]| Point(x, y, z)).collect())
        .map_err(|e| e.to_string())
}
fn coords(p: Point) -> [f64; 3] {
    [p.0, p.1, p.2]
}

struct Hinge {
    start: Point,
    axis: Point,
}
impl Hinge {
    fn turn(&self, p: Point, angle: f64) -> Point {
        let v = p - self.start;
        let (s, c) = angle.sin_cos();
        self.start + v * c + self.axis.cross(v) * s + self.axis * (self.axis.dot(v) * (1. - c))
    }
    fn rotate(&self, pts: &mut [Point], angle: f64) {
        let end = pts.len() - 1;
        for p in &mut pts[1..end] {
            *p = self.turn(*p, angle);
        }
    }
}

pub(super) fn detector_lead(f: &Fixture) -> &'static str {
    if f.terminals["stages"].as_array().unwrap().len() == 3 {
        "J4"
    } else {
        "J3"
    }
}

pub(super) fn place(f: &mut Fixture, request: Option<f64>) -> Result<()> {
    let id = detector_lead(f);
    let original = points(&f.get(id)["route"])?;
    let chord = original[original.len() - 1] - original[0];
    let hinge = Hinge {
        start: original[0],
        axis: chord * (1. / chord.length()),
    };
    // Installed paths are sampled at equal arc intervals with a middle sample.
    let middle = original[original.len() / 2];
    let rod = &f.parts.iter().find(|p| p["ref"] == "Lp").unwrap()["induction"];
    let [x, y, z]: [f64; 3] =
        serde_json::from_value(rod["centerM"].clone()).map_err(|e| e.to_string())?;
    let centre = Point(x, y, z) * 1000.;
    let (s, c) = num(rod, "angleDeg").to_radians().sin_cos();
    let axis = Point(c, 0., -s);
    let distance = |angle| (hinge.turn(middle, angle) - centre).cross(axis).length();
    let home = distance(0.);
    let (mut low, mut high) = (-FRAC_PI_4, FRAC_PI_4);
    let (min, max) = (distance(low), distance(high));
    let mm = request.unwrap_or(home);
    if !(min..=max).contains(&mm) {
        return Err(format!("{id} 中点到磁棒轴线的距离超出范围"));
    }
    f.view["geometry"]["jumper"] = json!({"id":id,"home":home,"min":min,"max":max,"mm":mm});
    if mm == home {
        return Ok(());
    }
    for _ in 0..48 {
        let mid = (low + high) * 0.5;
        if distance(mid) < mm {
            low = mid;
        } else {
            high = mid;
        }
    }
    let angle = (low + high) * 0.5;
    let mut route = original.clone();
    hinge.rotate(&mut route, angle);
    paths::update(f, id, &original, &route)?;
    let wire = f.parts.iter_mut().find(|p| text(p, "ref") == id).unwrap();
    wire["params"]["route"] = json!(route.into_iter().map(coords).collect::<Vec<_>>());
    let tube = f.view["parts"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|o| o["userData"]["key"] == "jumpHeight")
        .ok_or("missing jumper spline")?;
    let mut spline = points(&tube["args"][0])?;
    hinge.rotate(&mut spline, angle);
    tube["args"][0] = json!(spline.into_iter().map(coords).collect::<Vec<_>>());
    Ok(())
}
