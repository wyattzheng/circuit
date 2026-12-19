use circuit_core::{Element, Result, Stamp, Var};
pub struct LogicRail {
    pub ohm: f64,
    pub volt: f64,
    pub gain: f64,
}
impl Element for LogicRail {
    fn ports(&self) -> usize {
        3
    }
    fn stamp(&self, id: &str, p: &[Var], s: &mut dyn Stamp) -> Result<()> {
        let i = crate::branch(id, &p[..2], s);
        s.a(&i, &i, self.ohm);
        s.drive(&i, id, -1., self.volt);
        s.a(&i, &p[1], self.gain - 1.);
        s.a(&i, &p[2], 1. - self.gain);
        Ok(())
    }
}
pub struct SenseAmp {
    pub ohm: f64,
    pub gain: f64,
}
impl Element for SenseAmp {
    fn ports(&self) -> usize {
        4
    }
    fn stamp(&self, id: &str, p: &[Var], s: &mut dyn Stamp) -> Result<()> {
        for (r, a) in [(2, 1.), (3, -1.)] {
            for (c, b) in [(2, 1.), (3, -1.), (0, -self.gain), (1, self.gain)] {
                s.a(&p[r], &p[c], a * b / self.ohm)
            }
        }
        s.thermal(
            id,
            &[(p[2].clone(), 1.), (p[3].clone(), -1.)],
            1. / self.ohm,
        );
        Ok(())
    }
}
