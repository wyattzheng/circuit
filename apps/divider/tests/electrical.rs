use circuit_core::{Circuit, Result, Var};
use circuit_elements::{Capacitor, Inductor, Resistor, VoltageSource};
use circuit_solver::{Solver, Window};

fn close(x: f64, y: f64, tol: f64) {
    assert!((x - y).abs() <= tol, "{x} versus {y}")
}

#[test]
fn two_dividers_share_a_definition_but_no_internal_nets() -> Result<()> {
    let mut divider = Circuit::new();
    divider.add("top", Resistor(1e3), ["in", "mid"])?;
    divider.add("bottom", Resistor(1e3), ["mid", "return"])?;
    let pair = divider.into_element(["in", "return"])?;
    let mut root = Circuit::new();
    root.add("battery", VoltageSource(6.), ["V", "0"])?;
    root.add("A", pair.clone(), ["V", "0"])?;
    root.add("B", pair, ["supply", "0"])?;
    root.add("load", Resistor(1e3), ["V", "supply"])?;
    root.add("tap", Resistor(1e3), ["supply", "0"])?;
    let s = Solver::compile(&root)?;
    close(s.voltage("A/mid", "0")?, 3., 1e-12);
    close(s.voltage("B/mid", "0")?, 1.2, 1e-12);
    assert!(s.voltage("mid", "0").is_err());
    assert_eq!(s.circuit().parts().len(), 7);
    Ok(())
}

fn rc() -> Result<Solver> {
    let mut c = Circuit::new();
    c.add("step", VoltageSource(0.), ["src", "0"])?;
    c.add("R", Resistor(1000.), ["src", "out"])?;
    c.add("C", Capacitor(1e-6), ["out", "0"])?;
    Solver::compile(&c)
}

#[test]
fn step_reaches_63_percent_and_windows_continue_exactly() -> Result<()> {
    let dt = 1e-3 / 4096.;
    let run = |s: &mut Solver, n| {
        s.advance(
            Window {
                dt,
                source: "step",
                samples: &vec![1.; n],
            },
            &Var::voltage("out"),
        )
    };
    let mut one = rc()?;
    let mut two = rc()?;
    let all = run(&mut one, 4096)?;
    let mut split = run(&mut two, 2048)?;
    split.extend(run(&mut two, 2048)?);
    assert_eq!(all, split);
    close(all[4095], 1. - (-1_f64).exp(), 5e-5);
    close(two.time(), 0.001, 1e-15);
    Ok(())
}

#[test]
fn failed_steps_roll_back_the_whole_block() -> Result<()> {
    let mut s = rc()?;
    let mut control = rc()?;
    let step = |s: &mut Solver, dt, samples: &[f64]| {
        s.advance(
            Window {
                dt,
                source: "step",
                samples,
            },
            &Var::voltage("out"),
        )
    };
    step(&mut s, 1e-5, &[2.])?;
    assert!(step(&mut s, 1e-5, &[3., f64::NAN]).is_err());
    assert!(step(&mut s, 2e-5, &[3.]).is_err());
    assert_eq!(s.time(), 1e-5);
    assert_eq!(
        step(&mut s, 1e-5, &[1.])?[0],
        step(&mut control, 1e-5, &[2., 1.])?[1]
    );
    Ok(())
}

#[test]
fn rc_cutoff_and_series_lc_resonance() -> Result<()> {
    let p = Var::voltage("out");
    let z = rc()?.ac(1e3 / std::f64::consts::TAU, "step", &p)?;
    close(z.re, 0.5, 1e-12);
    close(z.im, -0.5, 1e-12);
    let mut c = Circuit::new();
    c.add("V", VoltageSource(0.), ["in", "0"])?;
    c.add("L", Inductor(1e-3), ["in", "x"])?;
    c.add("C", Capacitor(1e-9), ["x", "out"])?;
    c.add("R", Resistor(100.), ["out", "0"])?;
    let s = Solver::compile(&c)?;
    close(
        s.ac(1e6 / std::f64::consts::TAU, "V", &p)?.magnitude(),
        1.,
        1e-12,
    );
    Ok(())
}

#[test]
fn rejects_bad_definitions_and_singular_systems() -> Result<()> {
    let mut c = Circuit::new();
    assert!(c.add("R", Resistor(1.), ["a"]).is_err());
    c.add("R", Resistor(1.), ["a", "b"])?;
    assert!(c.add("R", Resistor(1.), ["a", "0"]).is_err());
    assert!(Solver::compile(&c).is_err());
    assert!(c.into_element(["missing"]).is_err());
    let mut invalid = Circuit::new();
    invalid.add("R", Resistor(f64::INFINITY), ["a", "0"])?;
    assert!(Solver::compile(&invalid).is_err());
    Ok(())
}
