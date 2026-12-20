use am_bench::{
    fixture::{Configuration, Fixture, num},
    receiver::{Receiver, variable},
};
use circuit_core::Result;
use serde_json::json;

#[test]
fn bench_keeps_the_same_wire_and_the_same_sockets() -> Result<()> {
    let mut last = None;
    for (gap, tap, collector) in [(1.5, 1, "c1"), (10., 2, "c2"), (50., 5, "c3")] {
        let f = Fixture::load(&Configuration::wired_s9018(gap, tap)?)?;
        let part = |id: &str| f.parts.iter().find(|p| p["ref"] == id).unwrap();
        assert_eq!(part("CX")["pins"], json!(["couple3", "b3"]));
        assert_eq!(num(f.get("CX"), "farad"), 22e-12);
        assert_eq!(
            part("probe.extension")["pins"],
            json!([collector, "scope/hook"])
        );
        assert_eq!(part("C.comp")["pins"][0], f.probe_node());
        assert_eq!(part("pin.probe")["pins"][0], f.probe_node());
        assert!(f.parts.iter().all(|p| !matches!(
            p["ref"].as_str(),
            Some("CB1" | "CB2" | "CB3" | "C.stray.input" | "C.stray.return")
        )));
        let signal = &f.get("lead3")["route"];
        let endpoints = (signal[0].clone(), signal[4].clone());
        if let Some(prev) = last {
            assert_eq!(endpoints, prev)
        }
        last = Some(endpoints);
        assert!((num(f.get("lead3"), "mm") - 160.).abs() < 1e-9);
        let stub = &f.get("test.collector")["route"];
        for (i, j) in [(1, 2), (2, 1)] {
            assert!(
                (stub[i][0].as_f64().unwrap() - signal[j][0].as_f64().unwrap() - gap).abs() < 1e-9
            );
            assert_eq!(stub[i][1], signal[j][1]);
        }
        for id in ["test.collector", "probe.extension", "lead3"] {
            assert!(
                f.view["parts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|o| o["type"] == "wire" && o["args"][0] == f.get(id)["route"])
            );
        }
    }
    for bad in [0., -2., 1., 51., f64::NAN] {
        assert!(Fixture::load(&Configuration::wired_s9018(bad, 2)?).is_err());
    }
    Ok(())
}

#[test]
#[ignore = "solve the 3D field twice in release mode"]
fn wire_pair_is_reported_and_stamped_by_the_field() -> Result<()> {
    let sample = |gap| -> Result<(f64, f64)> {
        let r = Receiver::new(&Configuration::wired_s9018(gap, 2)?)?;
        let pf = num(&r.fixture.view["geometry"]["leadSpacing"], "mutualPF");
        let s = &r.solver;
        let e = s.equations();
        let node = |x| e.index[&variable(s, x)];
        let mutual = |name| -e.e[node("c2") * s.state().len() + node(name)] * 1e12;
        let total = mutual("s") + mutual("radio/antenna/wt");
        assert!(pf > 0. && total >= pf);
        Ok((pf, total))
    };
    let near = sample(2.)?;
    let far = sample(50.)?;
    assert!(near.0 > far.0 && near.1 > far.1);
    Ok(())
}

#[test]
fn installed_stages_define_the_probe_and_link() -> Result<()> {
    use am_bench::fixture::S9018Bench::{Pair, Triple};
    assert!(Pair.rf_test(50., 5).is_err());
    for (board, tap, id, wire, count) in [(Pair, 2, "C2", "J2", 2), (Triple, 5, "CX", "J3", 3)] {
        for opened in [false, true] {
            let mut cfg = board.rf_test(50., tap)?;
            if opened {
                cfg.changes.insert("link_open".into(), 1.);
            }
            let f = Fixture::load(&cfg)?;
            let has = |key: &str| f.parts.iter().any(|p| p["ref"] == key);
            let bench = &f.view["bench"];
            assert_eq!(bench["link"], id);
            assert_eq!(bench["connected"], !opened);
            assert_eq!(bench["taps"].as_array().unwrap().len(), count);
            assert_eq!(
                f.parts.iter().filter(|p| p["type"] == "S9018").count(),
                count
            );
            assert!(has(wire));
            assert_eq!(has(id), !opened);
            assert_eq!(has(&format!("pin.Cin{count}0")), !opened);
            assert_eq!(has(&format!("pin.Cin{count}1")), !opened);
            assert!(!has("D1") && !has("I.af") && !has("HP") && !has("AFbypass.C"));
            assert!(f.terminals.get("detector").is_none());
            let visible = |kind: &str| {
                f.view["parts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|p| p["type"] == kind && p["userData"]["key"] == id)
            };
            assert_eq!(visible("group"), !opened);
            assert!(visible("tube"));
            if board == Pair {
                assert!(!has("J3") && !has("QX") && !has("CX"));
                assert!(f.parts.iter().all(|p| {
                    !p["pins"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|pin| pin == "b3" || pin == "c3" || pin == "e3")
                }));
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "assemble two field solutions in release mode"]
fn passive_capacitances_use_the_same_two_terminals_in_both_directions() -> Result<()> {
    use am_bench::fixture::S9018Bench;
    for open in [false, true] {
        let mut c = S9018Bench::Pair.rf_test(50., 2)?;
        if open {
            c.changes.insert("link_open".into(), 1.);
        }
        let r = Receiver::new(&c)?;
        let s = &r.solver;
        let eq = s.equations();
        let node = |name| eq.index[&variable(s, name)];
        let mutual = |a, b| -eq.e[node(a) * s.state().len() + node(b)] * 1e12;
        for (a, b) in [
            ("b1", "c1"),
            ("b2", "c2"),
            ("couple2", "b2"),
            ("c2", "s"),
            ("radio/stage1/u1", "radio/stage1/k1"),
            ("radio/stage2/u2", "radio/stage2/k2"),
        ] {
            let pf = mutual(a, b);
            assert!(pf > 0. && (pf - mutual(b, a)).abs() < 1e-10, "{a} {b} {pf}");
        }
        let pf = mutual("couple2", "b2");
        if open {
            assert!(pf < 0.5)
        } else {
            assert!((22.0..22.5).contains(&pf))
        }
        assert!(s.circuit().get("J2").is_some());
        assert!(r.sound(512).is_err());
    }
    Ok(())
}

#[test]
fn desk_instruments_and_field_routes_share_the_board_frame() -> Result<()> {
    use am_bench::fixture::S9018Bench::{Pair, Triple};
    for (board, tap) in [(Pair, 2), (Triple, 5)] {
        let f = Fixture::load(&board.rf_test(50., tap)?)?;
        let view = &f.view;
        let xyz = |p: &serde_json::Value| serde_json::from_value::<[f64; 3]>(p.clone()).unwrap();
        let near =
            |p: [f64; 3], q: [f64; 3]| p.into_iter().zip(q).all(|(x, y)| (x - y).abs() < 1e-9);
        let [sx, _, sz] = xyz(&view["scopePosition"]);
        let [cx, _, cz] = xyz(&view["capacitorPosition"]);
        let [px, _, pz] = xyz(&view["power"]);
        assert!(sx < cx && cx < 0. && px > 0.);
        let part = |id: &str| f.parts.iter().find(|p| p["ref"] == id).unwrap();
        let rod = xyz(&view["antennaPosition"]);
        assert!(rod[2] < -28.);
        assert_eq!(
            rod,
            xyz(&part("Lp")["induction"]["centerM"]).map(|n| n * 1000.)
        );
        for (id, sign) in [("var+", -1.), ("var-", 1.)] {
            assert_eq!(
                xyz(&f.get(id)["route"][0]),
                [cx + 21., 19., cz + sign * 13.]
            );
        }
        let objects = view["parts"].as_array().unwrap();
        for (id, sign) in [("feed+", 1.), ("feed-", -1.)] {
            let route = &f.get(id)["route"];
            assert!(near(xyz(&route[0]), [px - 67., 13., pz + sign * 11.]));
            assert!(
                objects
                    .iter()
                    .any(|o| o["type"] == "wire" && o["args"][0] == *route)
            );
        }
        assert!(
            objects
                .iter()
                .any(|o| o["type"] == "tube" && near(xyz(&o["args"][0][0]), [px + 61., 12., pz]))
        );
        assert!(near(
            xyz(&part("DP.field")["induction"]["coilMM"]),
            [px - 7., 15., pz - 4.]
        ));
        assert_eq!(xyz(&f.get("DP.Csw")["location"]), [px, 12., pz + 5.]);
        let field = &part("loopField")["induction"];
        assert!(field.get("feed_projection").is_none());
        let matrix = field["matrixNH"].as_array().unwrap();
        let feed = matrix.len() - 1;
        for (i, row) in matrix.iter().enumerate() {
            assert_eq!(row[feed], matrix[feed][i]);
        }
        let coax = &view["shape"]["coax"];
        assert_eq!(*coax, f.get("probe.shield")["route"]);
        assert_eq!(
            xyz(coax.as_array().unwrap().last().unwrap()),
            [sx + 17., 22., sz - 92.]
        );
        assert_eq!(view["shape"]["path"], f.get("clip")["route"]);
    }
    Ok(())
}

#[test]
fn changing_the_probe_keeps_the_ground_clip_and_input_load() -> Result<()> {
    use am_bench::fixture::S9018Bench::{Pair, Triple};
    for (board, tap) in [(Pair, 1), (Pair, 2), (Triple, 1), (Triple, 2), (Triple, 5)] {
        let mut cfg = board.rf_test(5., tap)?;
        let ext = Fixture::load(&cfg)?;
        cfg.wiring.as_mut().unwrap().extension = false;
        let direct = Fixture::load(&cfg)?;
        assert_eq!(direct.probe_node(), direct.terminals["scope"]["tips"][tap]);
        assert_eq!(ext.probe_node(), "scope/hook");
        assert_eq!(ext.view["shape"]["end"], direct.view["shape"]["end"]);
        assert!((num(ext.get("clip"), "mm") - num(direct.get("clip"), "mm")).abs() < 1e-6);
        for id in ["R.probe", "C.comp", "C.tip"] {
            assert_eq!(ext.get(id), direct.get(id));
        }
        for f in [&ext, &direct] {
            let part = |id: &str| f.parts.iter().find(|p| p["ref"] == id).unwrap();
            for id in ["R.probe", "C.comp", "C.tip", "pin.probe"] {
                assert_eq!(part(id)["pins"][0], f.probe_node());
            }
            assert_eq!(f.get("pin.probe")["route"], f.view["shape"]["hook"]);
            assert_eq!(
                f.view["bench"]["extension"],
                f.parts.iter().any(|p| p["ref"] == "probe.extension")
            );
            assert_eq!(f.get("clip")["route"], f.view["shape"]["path"]);
            assert_eq!(part("clip")["pins"], json!(["guard", "G60"]));
        }
        cfg.wiring.as_mut().unwrap().collector_lead = false;
        let bare = Fixture::load(&cfg)?;
        assert!(
            !bare
                .parts
                .iter()
                .any(|p| p["ref"] == "test.collector" || p["ref"] == "probe.extension")
        );
        assert_eq!(direct.get("lead3"), bare.get("lead3"));
        assert_eq!(direct.get("pin.test.c2"), bare.get("pin.test.c2"));
    }
    Ok(())
}

#[test]
#[ignore = "solve each physical probe connection and nonlinear startup in release mode"]
fn spatial_feedback_depends_on_the_installed_conductors() -> Result<()> {
    use am_bench::{fixture::S9018Bench, oscillation::startup_record};
    // Check a band and a wide amplitude margin, not an exact oscillator tone.
    for (mm, extension, collector_lead, open, oscillates) in [
        (5., true, true, false, true),
        (5., false, true, false, false),
        (5., true, false, false, false),
        (5., false, false, false, false),
        (5., true, true, true, false),
        (50., true, true, false, false),
        (1.5, false, true, false, true),
        (1.5, false, false, false, false),
    ] {
        let mut cfg = S9018Bench::Pair.rf_test(mm, 2)?;
        let wiring = cfg.wiring.as_mut().unwrap();
        wiring.extension = extension;
        wiring.collector_lead = collector_lead;
        if open {
            cfg.changes.insert("link_open".into(), 1.);
        }
        let r = Receiver::new(&cfg)?;
        let geom = &r.fixture.view["geometry"]["leadSpacing"];
        assert_eq!(geom["extensionPF"].is_number(), extension);
        assert_eq!(geom["mutualPF"].is_number(), collector_lead);
        for key in ["hookPF", "returnPF", "shieldPF"] {
            assert!(geom[key].as_f64().unwrap() >= 0.);
        }
        let record = startup_record(&r)?;
        let hf = record["hf"].as_f64().unwrap();
        eprintln!(
            "{mm} mm, extension {extension}, test lead {collector_lead}, open {open}, {geom}, peak {} MHz, 2–8 MHz {} mV",
            num(&record, "hz") / 1e6,
            1000. * hf
        );
        if oscillates {
            assert!(hf > 0.1 && (2e6..8e6).contains(&num(&record, "hz")));
        } else {
            assert!(hf < 0.01);
        }
    }
    Ok(())
}
