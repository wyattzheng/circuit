use circuit_core::{PortLaw, Trial};

/// Differential pair driven by an external local oscillator.
pub struct Mixer {
    pub thermal: f64,
}
impl PortLaw for Mixer {
    fn width(&self) -> usize {
        1
    }
    fn dc(&self, _: &[f64], out: &mut [f64]) {
        out.fill(0.)
    }
    fn incremental(&self, t: Trial<'_>, out: &mut [f64]) -> f64 {
        let scale = 2. * self.thermal;
        let z = (t.delta[0] / scale).tanh();
        out[0] = -t.drive * scale * z;
        out[1] = -t.drive * (1. - z * z);
        0.
    }
}
