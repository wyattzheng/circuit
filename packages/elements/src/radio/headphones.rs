use circuit_core::{Element, Result, Stamp, Var};
/// Electromagnetic motor, diaphragm and ear cavity. Pressure state in kPa.
pub struct Headphones {
    pub ohm: f64,
    pub henry: f64,
    pub bl: f64,
    pub area: f64,
    pub mass: f64,
    pub stiffness: f64,
    pub volume: f64,
    pub damping: f64,
    pub leak: f64,
}
impl Element for Headphones {
    fn ports(&self) -> usize {
        2
    }
    fn stamp(&self, id: &str, p: &[Var], s: &mut dyn Stamp) -> Result<()> {
        let i = crate::branch(id, p, s);
        let [v, f, a] =
            ["velocity", "spring_force", "kPa"].map(|name| Var::Current(format!("{id}/{name}")));
        for (x, y, k) in [(&i, &v, self.bl), (&v, &f, 1.), (&v, &a, 1000. * self.area)] {
            s.a(x, y, k);
            s.a(y, x, -k)
        }
        for (x, k) in [
            (&i, self.henry),
            (&v, self.mass),
            (&f, 1. / self.stiffness),
            (&a, 1e6 * self.volume / (1.2 * 343. * 343.)),
        ] {
            s.e(x, x, k)
        }
        for (x, k) in [(i, self.ohm), (v, self.damping), (a, 1e6 / self.leak)] {
            s.a(&x, &x, k);
            s.thermal(id, &[(x, 1.)], k)
        }
        Ok(())
    }
}
