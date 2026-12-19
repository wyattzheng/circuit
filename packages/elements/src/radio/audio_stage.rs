use circuit_core::{Element, Result, Stamp, Var};
pub struct AudioStage {
    pub gain: f64,
    pub pole_hz: f64,
    pub rail_share: f64,
    pub output_ohm: f64,
    pub noise_v: f64,
}
impl Element for AudioStage {
    fn ports(&self) -> usize {
        6
    }
    fn stamp(&self, id: &str, p: &[Var], s: &mut dyn Stamp) -> Result<()> {
        let pole = [(2, 1.), (5, -1.)];
        for (r, a) in pole {
            for (c, b) in [(2, 1.), (5, -1.), (0, -self.gain), (1, self.gain)] {
                s.a(&p[r], &p[c], a * b)
            }
            for (c, b) in pole {
                s.e(&p[r], &p[c], a * b / (std::f64::consts::TAU * self.pole_hz))
            }
        }
        for (r, a) in [(3, 1.), (5, self.rail_share - 1.), (4, -self.rail_share)] {
            for (c, b) in [(3, 1.), (2, -1.)] {
                s.a(&p[r], &p[c], a * b / self.output_ohm)
            }
        }
        s.noise(
            id,
            &[(p[2].clone(), self.gain), (p[5].clone(), -self.gain)],
            self.noise_v.powi(2) + 4. * 1.380649e-23 * 298.15 * 900.,
        );
        Ok(())
    }
}
