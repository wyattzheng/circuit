/// Series LED and a current sink with a linear knee.
#[derive(Clone, Copy)]
pub struct Backlight {
    pub current: f64,
    pub vf: f64,
    pub slope: f64,
    pub knee: f64,
}
#[derive(Clone, Copy, Default)]
pub struct Light {
    pub amps: f64,
    pub volts: f64,
    pub relative: f64,
}
impl Default for Backlight {
    fn default() -> Self {
        Self {
            current: 0.015,
            vf: 2.7,
            slope: 12.,
            knee: 0.2,
        }
    }
}
impl Backlight {
    pub fn point(self, v: f64, duty: f64) -> Light {
        let on = self
            .current
            .min((v - self.vf).max(0.) / (self.slope + self.knee / self.current));
        Light {
            amps: duty * on,
            volts: if duty > 0. {
                v.min(self.vf + on * self.slope)
            } else {
                0.
            },
            relative: duty * on / self.current,
        }
    }
}
