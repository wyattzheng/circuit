use am_bench::{Kernel, Settings};
use circuit_core::Result;

#[test]
fn real_unplug_and_reinsert() -> Result<()> {
    let mut k = Kernel::default();
    let settings = Settings::default();
    let f = k.apply(1, settings)?;
    assert!(f.connected);
    assert!((f.volts - 6000. / 2000.012).abs() < 1e-10);
    assert!((f.amps - f.volts / 1000.).abs() < 1e-10);
    assert_eq!(f.seconds, 0.005);
    assert_eq!(f.trace.len(), 251);
    assert!((f.trace[25] / f.volts - 0.63212).abs() < 0.0005);
    let trace = f.trace.clone();
    let f = k.apply(
        2,
        Settings {
            depth_mm: -6.,
            ..settings
        },
    )?;
    assert!(!f.connected);
    assert_eq!(f.volts, 0.);
    assert!(f.trace.iter().all(|&v| v == 0.));
    let restored = k.apply(3, settings)?;
    assert_eq!(trace, restored.trace);
    Ok(())
}

#[test]
fn stale_and_invalid_commands_preserve_last_frame() -> Result<()> {
    let mut k = Kernel::default();
    let input = Settings {
        r1: 2200.,
        ..Settings::default()
    };
    k.apply(5, input)?;
    assert!(k.apply(4, Settings::default()).is_err());
    assert!(k.apply(6, Settings { r2: -1., ..input }).is_err());
    let current = k.frame().unwrap();
    assert_eq!(current.revision, 5);
    assert_eq!(current.settings, input);
    assert!((current.volts - 1.875).abs() < 1e-5);
    Ok(())
}
