use circuit_core::{Circuit, ClockedElement, DisplayState, Result, Surface};
use circuit_elements::instruments::{PanelDrive, PanelSettings, PanelState, Scan, Tft};

#[test]
fn surface_is_an_attribute_and_pixel_history_is_per_instance() -> Result<()> {
    let surface = Surface {
        width: 4,
        height: 3,
    };
    let mut root = Circuit::new();
    root.add(
        "display",
        Tft { surface },
        ["rail", "return", "rgb", "gate", "light"],
    )?;
    let resolved = root.expand()?;
    assert_eq!(
        resolved.get("display").unwrap().feature::<Surface>(),
        Some(&surface)
    );
    let model = Tft { surface };
    let mut a = PanelState::new(surface)?;
    let b = PanelState::new(surface)?;
    model.advance(
        &mut a,
        PanelDrive {
            words: &[0xffff; 12],
            settings: PanelSettings::default(),
            scan: Scan::Warm(12),
        },
    )?;
    assert!(a.transmission.iter().all(|x| *x > 0.9));
    assert!(a.mean_ua > 0.);
    assert_eq!(a.pixels().rgba.len(), 48);
    assert_eq!(b.frames, 0);
    assert!(b.voltage.iter().all(|x| *x == 0.));
    Ok(())
}

#[test]
fn row_holds_latched_color_and_failed_scan_does_not_commit() -> Result<()> {
    let surface = Surface {
        width: 2,
        height: 2,
    };
    let model = Tft { surface };
    let mut s = PanelState::new(surface)?;
    let input = |words, scan| PanelDrive {
        words,
        settings: PanelSettings::default(),
        scan,
    };
    model.advance(&mut s, input(&[0; 4], Scan::Warm(1)))?;
    model.advance(&mut s, input(&[0xffff; 4], Scan::Elapsed(1e-6)))?;
    let columns = s.drive.clone();
    model.advance(&mut s, input(&[0; 4], Scan::Elapsed(1e-6)))?;
    assert_eq!(columns, s.drive);
    let checkpoint = s.voltage.clone();
    assert!(
        model
            .advance(&mut s, input(&[0; 4], Scan::Elapsed(-1.)))
            .is_err()
    );
    assert_eq!(s.voltage, checkpoint);
    assert_eq!(s.phase, 2e-6);
    model.advance(&mut s, input(&[0; 4], Scan::Elapsed(0.009)))?;
    assert_ne!(columns, s.drive);
    assert_eq!(s.line, 1);
    Ok(())
}

#[test]
fn dark_backlight_preserves_stored_cell_voltage() -> Result<()> {
    let panel = Tft {
        surface: Surface {
            width: 1,
            height: 1,
        },
    };
    let mut s = PanelState::new(panel.surface)?;
    panel.advance(
        &mut s,
        PanelDrive {
            words: &[0xffff],
            settings: PanelSettings {
                duty: 0.,
                ..Default::default()
            },
            scan: Scan::Warm(2),
        },
    )?;
    assert_eq!(s.pixels().rgba, [0, 0, 0, 255]);
    assert_eq!(s.light.amps, 0.);
    assert!(s.voltage[0].abs() > 1.);
    Ok(())
}
