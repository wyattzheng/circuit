use am_bench::fixture::{Configuration, Fixture, num};
use serde_json::Value;

fn part<'a>(f: &'a Fixture, id: &str) -> &'a Value {
    f.parts.iter().find(|p| p["ref"] == id).unwrap()
}
fn spline(f: &Fixture) -> &Value {
    &f.view["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["userData"]["key"] == "jumpHeight")
        .unwrap()["args"][0]
}
fn check_rotation(before: &Value, after: &Value) {
    let path = |a: &Value| serde_json::from_value::<Vec<[f64; 3]>>(a.clone()).unwrap();
    let (p, q) = (path(before), path(after));
    assert_eq!(p.len(), q.len());
    assert_eq!(p.first(), q.first());
    assert_eq!(p.last(), q.last());
    assert_ne!(p[p.len() / 2], q[q.len() / 2]);
    let segment = |p: &[[f64; 3]]| {
        (0..3)
            .map(|k| (p[0][k] - p[1][k]).powi(2))
            .sum::<f64>()
            .sqrt()
    };
    for (a, b) in p.windows(2).zip(q.windows(2)) {
        assert!((segment(a) - segment(b)).abs() < 1e-10);
    }
}

#[test]
fn installed_lead_preserves_sockets_and_length_and_updates_fields() -> Result<(), String> {
    for index in 0..6 {
        let mut c = Configuration {
            index,
            cells: index % 2 == 1,
            tank: index == 5,
            ..Default::default()
        };
        let home = Fixture::load(&c)?;
        let j = &home.view["geometry"]["jumper"];
        let id = if index < 3 { "J3" } else { "J4" };
        assert_eq!(j["id"], id);
        c.jumper_mm = Some(num(j, "home"));
        assert_eq!(Fixture::load(&c)?.parts, home.parts);
        for mm in [num(j, "min"), num(j, "max")] {
            c.jumper_mm = Some(mm);
            let f = Fixture::load(&c)?;
            assert_eq!(part(&home, id)["pins"], part(&f, id)["pins"]);
            let (a, b) = (home.get(id), f.get(id));
            check_rotation(&a["route"], &b["route"]);
            check_rotation(spline(&home), spline(&f));
            let p = &b["route"][b["route"].as_array().unwrap().len() / 2];
            let d = (p[1].as_f64().unwrap() - 12.).hypot(p[2].as_f64().unwrap() + 68.);
            assert!((d - mm).abs() < 1e-9);
            assert_eq!(a["conductor_ohm"], b["conductor_ohm"]);
            assert_ne!(a["terms"], b["terms"]);
            let matrix = &part(&f, "loopField")["induction"]["matrixNH"];
            let original = &part(&home, "loopField")["induction"]["matrixNH"];
            assert_ne!(matrix[3][0], original[3][0]);
            for i in 0..matrix.as_array().unwrap().len() {
                assert_eq!(matrix[i][3], matrix[3][i]);
                if i != 3 {
                    assert_eq!(matrix[i][0], original[i][0]);
                }
            }
        }
        c.jumper_mm = Some(num(j, "max") + 1.);
        assert!(Fixture::load(&c).is_err());
        c.open = true;
        assert!(Fixture::load(&c)?.view["geometry"]["jumper"].is_null());
    }
    Ok(())
}

#[test]
fn moving_the_probe_does_not_double_count_its_proximity_loss() -> Result<(), String> {
    let mut c = Configuration {
        tap: Some(2),
        ..Default::default()
    };
    let f = Fixture::load(&c)?;
    c.jumper_mm = Some(num(&f.view["geometry"]["jumper"], "home") + 1e-8);
    let moved = Fixture::load(&c)?;
    for id in ["J3", "J2", "lead0"] {
        let r = |f: &Fixture| f.get(id)["terms"][0][1].as_f64().unwrap();
        assert!((r(&f) - r(&moved)).abs() < 1e-12);
    }
    Ok(())
}
