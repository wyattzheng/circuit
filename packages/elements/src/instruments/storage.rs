/// Analytic sample-and-hold cell. C in F, both resistances in ohms.
pub(super) struct Storage {
    pub c: f64,
    pub on: f64,
    pub off: f64,
}
impl Storage {
    pub fn track(&self, seconds: f64) -> (f64, f64) {
        let keep = (-seconds * (1. / self.on + 1. / self.off) / self.c).exp();
        (keep, (1. - keep) / (1. + self.on / self.off))
    }
    pub fn hold(&self, seconds: f64) -> f64 {
        (-seconds / (self.off * self.c)).exp()
    }
}
