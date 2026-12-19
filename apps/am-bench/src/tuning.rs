/// A monotone mechanical adjustment. One grip draws its aiming bias and slip
/// interval once. Repainting at the same position cannot introduce drift.
pub struct Dial {
    seed: u32,
    origin: f64,
    bias: f64,
    slip: f64,
}
impl Default for Dial {
    fn default() -> Self {
        Self {
            seed: 9018,
            origin: 22.,
            bias: 0.,
            slip: 0.02,
        }
    }
}
impl Dial {
    fn sample(&mut self) -> f64 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        self.seed as f64 / 4294967296.
    }
    pub fn grip(&mut self, origin: f64) {
        self.origin = origin;
        self.bias = 0.08 * (self.sample() - self.sample());
        self.slip = 0.02 + 0.02 * self.sample()
    }
    pub fn adjust(&mut self, aim: f64, dir: i32) -> f64 {
        if dir != 0 {
            return ((aim * 100.).round()
                + dir.signum() as f64 * (1. + (3. * self.sample()).floor()))
            .clamp(2200., 36500.)
                / 100.;
        }
        if aim <= 22. || aim >= 365. || aim == self.origin {
            return aim.clamp(22., 365.);
        }
        let travel = ((aim - self.origin).abs() / 0.24).min(1.);
        let step = ((aim + self.bias * travel - self.origin) / self.slip).round();
        (((self.origin + step * self.slip) * 100.).round() / 100.).clamp(22., 365.)
    }
}
#[test]
fn grip_is_repeatable() {
    let mut d = Dial::default();
    d.grip(55.27);
    let v = d.adjust(55.75, 0);
    assert_eq!(d.adjust(55.75, 0), v);
    assert!(d.adjust(v, 1) > v);
    assert_eq!(d.adjust(55.27, 0), 55.27)
}
