use circuit_core::{Element, Result, Stamp, Var};
/// The junction has its own zero-bias capacitor in the circuit.
/// The incremental law accounts for additional conduction and depletion charge.
#[derive(Clone, Copy)]
pub struct TwoAp10 {
    pub junction_f: f64,
    pub saturation: f64,
    pub thermal: f64,
}
impl Element for TwoAp10 {
    fn ports(&self) -> usize {
        2
    }
    fn stamp(&self, id: &str, p: &[Var], s: &mut dyn Stamp) -> Result<()> {
        let g = self.saturation / self.thermal;
        if !(g > 0. && self.thermal > 0.) {
            return Err("invalid junction".into());
        }
        for (a, b) in [(&p[0], &p[1]), (&p[1], &p[0])] {
            s.a(a, a, g);
            s.a(a, b, -g)
        }
        s.thermal(id, &[(p[0].clone(), 1.), (p[1].clone(), -1.)], g);
        s.law(
            id,
            &[(p[0].clone(), p[1].clone())],
            std::rc::Rc::new(*self),
            &[],
        );
        Ok(())
    }
}

impl circuit_core::PortLaw for TwoAp10 {
    fn width(&self) -> usize {
        1
    }
    fn dc(&self, v: &[f64], out: &mut [f64]) {
        let x = (v[0] / self.thermal).min(37.);
        out[0] = self.saturation * libm::expm1(x);
        out[1] = self.saturation * x.exp() / self.thermal;
    }
    fn incremental(&self, t: circuit_core::Trial<'_>, out: &mut [f64]) -> f64 {
        let v = t.delta[0];
        let a = v.min(0.175);
        let s = (1. - a / 0.35).sqrt();
        let dq = self.junction_f * (1. / s - 1.);
        let cap = t.scale * (self.junction_f * a * a / (0.35 * (1. + s) * (1. + s)) + dq * (v - a));
        let current = self.saturation * (v / self.thermal).min(37.).exp_m1();
        out[0] = current + cap - t.history;
        out[1] = (current + self.saturation) / self.thermal + t.scale * dq;
        cap
    }
    fn damping(&self, d: &[f64], _: bool) -> f64 {
        d[0].abs() / 0.08
    }
    fn seed(&self, d: &mut [f64]) {
        if d[0] > 0.65 {
            d[0] = 0.25
        }
    }
}
