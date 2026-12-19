//! Single-sided line amplitudes measured at the probe tip, in dBV RMS.
use super::Transform;
use circuit_core::Result;
use std::f64::consts::{SQRT_2, TAU};

#[derive(Clone, Copy)]
pub struct Band {
    pub start_hz: f64,
    pub end_hz: f64,
}

pub struct Spectrum {
    pub bin_hz: f64,
    pub clipped: bool,
    pub flat: bool,
    pub dbv: Vec<f64>,
}
impl Spectrum {
    /// Signed 8-bit samples. A periodic Hann window suppresses leakage.
    /// Subtract the window-weighted DC level before measuring AC components.
    pub fn measure(codes: &[i16], rate: f64, volts_per_code: f64) -> Result<Self> {
        let n = codes.len();
        if n < 4
            || !n.is_multiple_of(2)
            || ![rate, volts_per_code]
                .iter()
                .all(|x| x.is_finite() && *x > 0.)
        {
            return Err("invalid FFT record".into());
        }
        let mut factors = n >> n.trailing_zeros();
        while factors.is_multiple_of(5) {
            factors /= 5;
        }
        if factors != 1 {
            return Err("unsupported FFT length".into());
        }
        let clipped = codes.iter().any(|&x| x >= 127 || x <= -128);
        let bin_hz = rate / n as f64;
        if codes.iter().all(|&x| x == codes[0]) {
            return Ok(Self {
                bin_hz,
                clipped,
                flat: true,
                dbv: vec![f64::NEG_INFINITY; n / 2 + 1],
            });
        }
        let mut sum = 0.;
        let mut dc = 0.;
        let reference = codes[0] as f64;
        let mut input = Vec::with_capacity(n);
        for (k, &code) in codes.iter().enumerate() {
            let w = 0.5 - 0.5 * (TAU * k as f64 / n as f64).cos();
            input.push(w);
            sum += w;
            dc += w * (code as f64 - reference);
        }
        for (w, &code) in input.iter_mut().zip(codes) {
            *w *= (code as f64 - reference) - dc / sum;
        }
        let mut re = vec![0.; n];
        let mut im = vec![0.; n];
        Transform::new(n).apply(&input, &vec![0.; n], &mut re, &mut im, 1);
        re.truncate(n / 2 + 1);
        re[0] = f64::NEG_INFINITY;
        for (k, x) in re.iter_mut().enumerate().skip(1) {
            // Nyquist has no conjugate partner. Other bins represent a sinusoid.
            let scale = if k == n / 2 { 1. } else { SQRT_2 };
            *x = 20. * (x.hypot(im[k]) * scale * volts_per_code / sum).log10();
        }
        Ok(Self {
            bin_hz,
            clipped,
            flat: false,
            dbv: re,
        })
    }
    pub fn bins(&self, band: Band) -> impl Iterator<Item = (usize, f64)> + '_ {
        let start = ((band.start_hz / self.bin_hz).ceil() as usize).max(1);
        let end = (band.end_hz / self.bin_hz).floor() as usize;
        self.dbv
            .iter()
            .copied()
            .enumerate()
            .take(end.saturating_add(1))
            .skip(start)
    }
    /// Estimate an isolated line between bins using a quadratic fit in dB.
    /// The bin spacing remains rate / record length.
    pub fn peak(&self, band: Band) -> Option<(f64, f64)> {
        let (k, db) = self
            .bins(band)
            .filter(|(_, v)| v.is_finite())
            .max_by(|a, b| a.1.total_cmp(&b.1))?;
        if k > 1 && k + 1 < self.dbv.len() {
            let (l, r) = (self.dbv[k - 1], self.dbv[k + 1]);
            if l.is_finite() && r.is_finite() && db > l && db > r {
                let delta = 0.5 * (l - r) / (l + r - 2. * db);
                let hz = (k as f64 + delta) * self.bin_hz;
                if (band.start_hz..=band.end_hz).contains(&hz) {
                    return Some((hz, db - 0.25 * (l - r) * delta));
                }
            }
        }
        Some((k as f64 * self.bin_hz, db))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const BAND: Band = Band {
        start_hz: 0.,
        end_hz: 2e6,
    };
    #[test]
    fn calibrated_tones_and_dc() {
        let samples: Vec<_> = (0..50000)
            .map(|k| (30. + 64. * (TAU * k as f64 * 990e3 / 200e6).sin()).round() as i16)
            .collect();
        let spec = Spectrum::measure(&samples, 200e6, 0.2 / 32.).unwrap();
        let (hz, db) = spec.peak(BAND).unwrap();
        assert_eq!(spec.bin_hz, 4000.);
        assert!((hz - 990e3).abs() < 50.);
        assert!((db - 20. * (0.4 / SQRT_2).log10()).abs() < 0.4);
        assert!(!spec.clipped);
        let dc = Spectrum::measure(&[127; 100], 200e6, 0.2 / 32.).unwrap();
        assert!(dc.peak(BAND).is_none());
        assert!(dc.clipped && dc.flat);
        assert!(!spec.flat);
        assert!(Spectrum::measure(&[0; 42], 200e6, 1.).is_err());
    }
    #[test]
    fn separate_weak_station_and_check_nyquist() {
        let samples: Vec<_> = (0..40000)
            .map(|k| {
                let t = TAU * k as f64 / 10e6;
                (50. * (990e3 * t).cos() + 5. * (999e3 * t).sin() + 10. * (5e6 * t).cos()).round()
                    as i16
            })
            .collect();
        let spec = Spectrum::measure(&samples, 10e6, 0.001).unwrap();
        let weak = Band {
            start_hz: 995e3,
            end_hz: 1003e3,
        };
        let (hz, db) = spec.peak(weak).unwrap();
        assert_eq!(spec.bin_hz, 250.);
        assert!((hz - 999e3).abs() < 2.);
        assert!((spec.peak(BAND).unwrap().1 - db - 20.).abs() < 0.1);
        assert!((spec.dbv[20000] + 40.).abs() < 0.1);
    }
}
