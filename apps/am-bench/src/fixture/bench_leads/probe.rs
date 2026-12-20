//! The compensated probe and its return move as an assembly. Only the
//! extended connection inserts a wire between the collector and the hook.
use super::{
    BENCH_SCOPE, Fixture, PI, Point, Result, cable, coords, json, length, part, paths, point,
    points, route_wire, tube,
};

fn extension(f: &mut Fixture, tip: Point, anchor: Point) -> Result<f64> {
    let bend = (tip + anchor) * 0.5 + Point(0., 12., 0.);
    let route = [tip, bend, anchor];
    let mm = length(&route);
    let radius = 0.29;
    let hook = "scope/hook";
    let node = f.terminals["scope"]["tips"][f.tap].clone();
    f.terminals["scope"]["probeInput"] = json!(hook);
    for id in ["R.probe", "C.comp", "C.tip", "pin.probe"] {
        let p = part(f, id)?;
        if p["pins"][0] != node {
            return Err("probe connection mismatch".into());
        }
        p["pins"][0] = json!(hook);
    }
    let signal = route.map(coords);
    f.parts.push(
        json!({"ref":"probe.extension","type":"Wire","pins":[node,hook],
        "params":{"mm":mm,"core_mm":radius,"jacket_mm":0.7,"epsilon_r":2.6,"route":signal,
        "ohm":0.024+1.72e-5*mm/(PI*radius*radius),
        "henry":2e-10*mm*((2.*mm/radius).ln()-0.75)}}),
    );
    tube(f, "probe", &json!(signal), 0.7, 0xb5332e)?;
    Ok(mm)
}

fn direction(v: Point) -> Point {
    v * (1. / v.length())
}

// Preserve the length of the ground lead when hooking directly to the post.
// The loose section arches above the table. Both ground contacts stay fixed.
fn direct_return(start: Point, end: Point, mm: f64) -> Result<Vec<Point>> {
    let slack = |height| {
        cable(&[
            start,
            Point(65., 41., 2.),
            Point(91., height, 42.),
            Point(80., 17., 65.),
            end,
        ])
    };
    let (mut low, mut high) = (22., mm);
    for _ in 0..48 {
        let mid = 0.5 * (low + high);
        if length(&slack(mid)) > mm {
            high = mid;
        } else {
            low = mid;
        }
    }
    let path = slack(low);
    if (length(&path) - mm).abs() > 1e-6 {
        return Err("probe ground lead cannot reach socket".into());
    }
    Ok(path)
}

pub(super) fn place(f: &mut Fixture, extended: bool) -> Result<()> {
    let tip = point(&f.view["shape"]["t"])?;
    let end = point(&f.view["shape"]["end"])?;
    let old_hook = points(&f.get("pin.probe")["route"])?;
    let old_clip = points(&f.get("clip")["route"])?;
    let remote = tip + Point(58.76, 19., -49.24);
    let upright = direction(Point(-0.12, 0.99, -0.06));
    let return_path = cable(&[
        remote + upright * 18.,
        Point(97., 43., 0.),
        Point(98., 19., 53.),
        Point(68., 18., 71.),
        end,
    ]);
    let (anchor, dir, mm, clip) = if extended {
        (remote, upright, extension(f, tip, remote)?, return_path)
    } else {
        let tilt = direction(Point(0.61, 0.78, -0.12));
        (
            tip,
            tilt,
            0.,
            direct_return(tip + tilt * 18., end, length(&return_path))?,
        )
    };
    let at = |s| anchor + dir * s;
    let hook = [anchor, at(0.8) + Point(0., 0., 0.85), at(2.5), at(5.)].map(coords);
    let shape = &mut f.view["shape"];
    shape["t"] = json!(coords(anchor));
    shape["hook"] = json!(hook);
    shape["path"] = json!(clip.iter().copied().map(coords).collect::<Vec<_>>());
    shape["length"] = json!(length(&clip));
    let [x, y, z] = BENCH_SCOPE;
    let jack = Point(x + 17., y + 22., z - 92.);
    let coax = cable(&[
        at(70.),
        at(83.) + Point(0., 7., -9.),
        Point(28., 74., -78.),
        Point(-90., 40., -110.),
        Point(-170., 29., -115.),
        jack + Point(0., 0., -21.),
        jack,
    ])
    .into_iter()
    .map(coords)
    .collect::<Vec<_>>();
    shape["coax"] = json!(coax);
    f.view["geometry"]["probeMM"] = json!(length(&clip));
    f.view["geometry"]["extensionMM"] = json!(mm);
    part(f, "pin.probe")?["params"]["route"] = json!(hook);
    route_wire(&mut part(f, "clip")?["params"], &clip)?;
    // Only the shield faces the external field. Inner conductor to shield
    // capacitance is already in the scope's coax ladder.
    f.parts.push(
        json!({"ref":"probe.shield","type":"Geometry","pins":["guard"],
        "params":{"type":"ConductivePath","kind":"shield","radius":1.42,"route":coax}}),
    );
    paths::shift_loop(
        f,
        &[
            ("clip".into(), old_clip),
            ("pin.probe".into(), old_hook),
            ("probe.extension".into(), vec![]),
        ],
        "clip",
    )?;
    Ok(())
}
