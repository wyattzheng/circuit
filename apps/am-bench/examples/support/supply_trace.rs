//! One transient solve. All observation rows are read-only and simultaneous.
//! One 10x probe loads the node selected by the fixture.
use am_bench::supply::SupplyState;
use am_bench::{
    receiver::{Receiver, dot, row},
    supply::SupplyDrive,
};
use circuit_core::Result;
use circuit_solver::mul;
use std::f64::consts::TAU;

pub const TUNE: f64 = 810000.;
pub struct Run {
    pub fs: f64,
    pub ms: f64,
    pub pwm: bool,
    pub carrier_mv: f64,
}

impl Run {
    pub fn capture(&self, r: &Receiver, probes: &[(&str, &str)]) -> Result<Vec<Vec<f64>>> {
        let fs = self.fs;
        let s = &r.solver;
        let w = s.stream(fs, TUNE, None)?;
        let driver = SupplyDrive::new(r, &w, fs)?;
        let obs: Vec<_> = probes.iter().flat_map(|&(a, b)| row(s, a, b)).collect();
        // Reuse the two winding source weights, with no audio modulation.
        // The optional carrier is specified by its small-signal Q2.C level.
        let (rf, peak) = if self.carrier_mv == 0. {
            (Vec::new(), 0.)
        } else {
            let tx = &s.equations().drives["TX.990"];
            let response = s.harmonic(TUNE, tx, false)?;
            let (re, im) = response.split_at(w.n);
            let tip = row(s, "c2", "guard");
            let gain = dot(&tip, re).hypot(dot(&tip, im));
            if !(gain > 0. && gain.is_finite()) {
                return Err("invalid carrier transfer".into());
            }
            (mul(&w.k, tx), self.carrier_mv * 1e-3 * 2f64.sqrt() / gain)
        };
        let warm = (fs * 0.002).round() as usize;
        let count = (self.ms * fs / 1e3).round() as usize;
        let zeros = vec![0.; w.n * 4096];
        eprintln!(
            "{} nodes, CV {:.3} pF, bias {:?}, fs {}, carrier input peak {} V",
            w.n,
            r.cv,
            mul(&obs, s.state()),
            fs,
            peak
        );
        let mut state = SupplyState::default();
        state.bridge.duty = driver.initial_duty();
        let mut hist = vec![];
        let mut out: Vec<_> = probes.iter().map(|_| Vec::with_capacity(count)).collect();
        let mut previous = 0.;
        for off in (0..warm + count).step_by(4096) {
            let n = 4096.min(warm + count - off);
            let mut y = w.run(&zeros[..n * w.n], &zeros[..n], n, &obs, &hist, |i, x, a| {
                if self.pwm {
                    driver.advance(&mut state, x, a)?;
                }
                if peak != 0. {
                    let t = (off + i) as f64 / fs;
                    let v = peak * (TAU * TUNE * t).sin() * (t / 0.0001).min(1.);
                    for (b, d) in a.iter_mut().zip(&rf) {
                        *b += d * (v + previous);
                    }
                    previous = v;
                }
                Ok(())
            })?;
            hist = y.split_off(n * probes.len());
            for (trace, chunk) in out.iter_mut().zip(y.chunks_exact(n)) {
                trace.extend_from_slice(&chunk[warm.saturating_sub(off).min(n)..]);
            }
        }
        if state.adapter.pulses != 0 {
            eprintln!(
                "input adapter: {} groups, {} pulses in {:.3} ms including warm-up",
                state.adapter.packets,
                state.adapter.pulses,
                self.ms + 2.
            );
        }
        Ok(out)
    }
}
