use am_bench::{
    fixture::{Configuration, Fixture},
    hardware::ROD,
};
use std::collections::BTreeSet;

#[test]
fn routing_and_geometry_agree_for_all_probe_positions() -> Result<(), String> {
    for index in 0..6 {
        let taps = if index >= 3 { 6 } else { 5 };
        for tap in 0..taps {
            let f = Fixture::load(&Configuration {
                index,
                tap: Some(tap),
                ..Default::default()
            })?;
            let part = |id: &str| f.parts.iter().find(|p| p["ref"] == id).unwrap();
            assert_eq!(f.view["geometry"]["tap"], tap);
            let tip = &f.terminals["scope"]["tips"][tap];
            assert!(tip.is_string());
            assert_eq!(&part("pin.probe")["pins"][0], tip);
            assert_eq!(&part("R.probe")["pins"][0], tip);
            assert_eq!(part("Lp")["induction"]["turns"], ROD.primary);
            assert_eq!(part("Ls")["induction"]["turns"], ROD.secondary);
            assert_eq!(
                part("Lp")["induction"]["radiusM"].as_f64().unwrap() * 2000.,
                ROD.diameter_mm
            );
        }
    }
    Ok(())
}

#[test]
fn power_and_lead_options_compose_without_duplicate_devices() -> Result<(), String> {
    for index in 0..6 {
        for &tank in if index % 3 == 2 {
            &[true, false][..]
        } else {
            &[false][..]
        } {
            for cells in [false, true] {
                for open in [false, true] {
                    let f = Fixture::load(&Configuration {
                        index,
                        cells,
                        open,
                        tank,
                        ..Default::default()
                    })?;
                    let refs: BTreeSet<_> =
                        f.parts.iter().map(|p| p["ref"].as_str().unwrap()).collect();
                    assert_eq!(refs.len(), f.parts.len());
                    assert_eq!(refs.contains("DP.bridge"), !cells);
                    assert_eq!(refs.contains("Insulation.50b"), open);
                    assert_eq!(refs.contains("if1"), index % 3 == 2);
                    assert_eq!(refs.contains("Lf"), index % 3 == 1);
                    assert_eq!(refs.contains("QX"), index >= 3);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn user_changes_replace_nominal_values_and_keep_contact_loss() -> Result<(), String> {
    let mut config = Configuration::default();
    config.changes.insert("R1".into(), 5100.);
    config.changes.insert("C1".into(), 100e-12);
    let f = Fixture::load(&config)?;
    assert!((f.get("R1")["ohm"].as_f64().unwrap() - 5100.012).abs() < 1e-8);
    assert_eq!(f.get("C1")["farad"], 100e-12);
    config.changes.insert("R1".into(), f64::NAN);
    assert!(Fixture::load(&config).is_err());
    Ok(())
}
