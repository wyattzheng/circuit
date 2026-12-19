//! Exercise an external law without importing the component library.
use circuit_core::{Circuit, Element, PortLaw, Result, Stamp, Trial, Var};
use circuit_solver::Solver;
use std::rc::Rc;

struct Cubic;

impl PortLaw for Cubic {
    fn width(&self) -> usize {
        1
    }
    fn dc(&self, v: &[f64], out: &mut [f64]) {
        out[0] = v[0].powi(3);
        out[1] = 3. * v[0].powi(2);
    }
    fn incremental(&self, t: Trial<'_>, out: &mut [f64]) -> f64 {
        self.dc(&[t.bias[0] + t.delta[0]], out);
        out[0] -= t.current[0];
        0.
    }
}

struct Load;
impl Element for Load {
    fn ports(&self) -> usize {
        1
    }
    fn stamp(&self, id: &str, p: &[Var], s: &mut dyn Stamp) -> Result<()> {
        let x = &p[0];
        s.a(x, x, 1.);
        s.drive(x, id, 1., 2.);
        s.law(
            id,
            &[(x.clone(), Var::voltage("0"))],
            Rc::new(Cubic),
            &[0.5],
        );
        Ok(())
    }
}

#[test]
fn arbitrary_port_count_and_continuation() -> Result<()> {
    for count in [1, 2, 9, 13] {
        let mut c = Circuit::new();
        for j in 0..count {
            c.add(&format!("load{j}"), Load, [&format!("v{j}")])?;
        }
        let s = Solver::compile(&c)?;
        assert!(s.state().iter().all(|x| (x - 1.).abs() < 1e-10));
        let w = s.stream(1e6, 1e4, None)?;
        assert_eq!(w.m, count);
        let obs = &s.equations().drives["load0"];
        // Trapezoid uses both endpoints. Add 0.1 A per node after the first sample.
        let mut q = vec![0.; 6 * count];
        q[count..2 * count].fill(0.1 * w.k[0]);
        q[2 * count..].fill(0.2 * w.k[0]);
        let run = |q: &[f64], steps, history: &[f64]| {
            w.run(q, &vec![0.; steps], steps, obs, history, |_, _, _| Ok(()))
        };
        let whole = run(&q, 6, &[])?;
        let a = run(&q[..count * 3], 3, &[])?;
        let b = run(&q[count * 3..], 3, &a[3..])?;
        assert_eq!(&whole[3..], &b);
        for dx in &whole[1..6] {
            let x = 1. + dx;
            assert!((x + x.powi(3) - 2.1).abs() < 2e-8);
        }
    }
    Ok(())
}
