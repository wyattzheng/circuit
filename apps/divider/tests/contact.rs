use circuit_core::{Circuit, Point, Result, Var};
use circuit_elements::{Contact, Pin, Resistor, Socket, VoltageSource};
use circuit_solver::Solver;

fn pair(x: f64, depth: f64) -> Result<Circuit> {
    let mut c = Circuit::new();
    c.add("source", VoltageSource(6.), ["tip", "0"])?;
    c.place("p", Pin::default(), ["tip"], Point(x, -depth, 0.))?;
    c.add("hole", Socket::default(), ["load"])?;
    c.add("R", Resistor(1e3), ["load", "0"])?;
    c.register(Contact)?;
    Ok(c)
}

#[test]
fn contact_law_tracks_old_fixture_and_never_accumulates() -> Result<()> {
    for (depth, r) in [(5., 0.012), (4., 0.012), (2., 0.036)] {
        let c = pair(0.4, depth)?;
        for _ in 0..2 {
            let s = Solver::compile(&c)?;
            let i = -s.value(&Var::Current("source".into()))?;
            assert!((6. / i - 1000. - r).abs() < 1e-7);
            let parts = s.circuit().parts();
            assert_eq!(parts.len(), 5);
            assert_eq!(
                parts[4].origin.as_ref().unwrap().participants,
                ["p", "hole"]
            );
        }
    }
    Ok(())
}
#[test]
fn outside_socket_and_shallow_insertions_do_not_conduct() -> Result<()> {
    for (x, depth) in [(0., 1.), (0., -6.), (0.401, 4.), (0., 5.1)] {
        let s = Solver::compile(&pair(x, depth)?)?;
        assert_eq!(s.voltage("load", "0")?, 0.);
        assert_eq!(s.circuit().parts().len(), 4);
    }
    Ok(())
}
#[test]
fn sharing_an_occupied_socket_fails() -> Result<()> {
    let mut c = pair(0., 4.)?;
    c.place("extra", Pin::default(), ["tip"], Point(0., -3., 0.))?;
    assert!(c.expand().is_err());
    assert!(c.register(Contact).is_err());
    Ok(())
}
#[test]
fn child_placement_can_mate_with_parent() -> Result<()> {
    let mut c = pair(0., -6.)?;
    let mut child = Circuit::new();
    child.place("lead", Pin::default(), ["in"], Point(7., 0., 0.))?;
    c.place(
        "plug",
        child.into_element(["in"])?,
        ["tip"],
        Point(-7., -4., 0.),
    )?;
    let s = Solver::compile(&c)?;
    assert!(s.voltage("load", "0")? > 5.99);
    assert_eq!(s.circuit().get("plug/lead").unwrap().at, Point(0., -4., 0.));
    Ok(())
}
