//! Reduced discontinuous flyback. This models a possible isolated input
//! adapter; the controller and transformer in the actual adapter are unknown.
use crate::Lead;
use circuit_core::{ClockedElement, Element, Result, Stamp, Var};

pub struct Flyback {
    pub switch: Lead,
    pub rectified_v: f64,
    pub output_v: f64,
    pub turns_ratio: f64,
    pub magnetizing_h: f64,
    pub peak_a: f64,
    pub efficiency: f64,
    pub reservoir_f: f64,
    pub window_v: f64,
    pub clock_hz: f64,
    pub spread: f64,
    pub edge_s: f64,
}
impl Element for Flyback {
    fn ports(&self) -> usize {
        2
    }
    fn features(&self) -> Vec<&dyn std::any::Any> {
        vec![self]
    }
    fn stamp(&self, id: &str, p: &[Var], s: &mut dyn Stamp) -> Result<()> {
        let values = [
            self.rectified_v,
            self.output_v,
            self.turns_ratio,
            self.magnetizing_h,
            self.peak_a,
            self.efficiency,
            self.reservoir_f,
            self.window_v,
            self.clock_hz,
            self.edge_s,
        ];
        if !values.iter().all(|x| *x > 0. && x.is_finite())
            || self.efficiency > 1.
            || self.window_v >= self.output_v
            || !(0.0..0.5).contains(&self.spread)
        {
            return Err(format!("invalid flyback parameters: {id}"));
        }
        self.switch.stamp(id, p, s)
    }
}

#[derive(Clone, Default)]
pub struct FlybackState {
    pub reservoir_delta_v: f64,
    pub packets: u64,
    pub pulses: u64,
    pub drive: [f64; 2],
    previous: [f64; 2],
    enabled: bool,
    age: f64,
    period: f64,
    on: f64,
    release: f64,
    drain: f64,
    rng: u32,
}
pub struct FlybackInput {
    pub dt: f64,
    pub load_a: f64,
}

impl ClockedElement for Flyback {
    type State = FlybackState;
    type Input<'a> = FlybackInput;
    fn advance(&self, s: &mut FlybackState, input: FlybackInput) -> Result<()> {
        let dt = input.dt;
        let v = self.output_v + s.reservoir_delta_v;
        if !(v > 0. && dt > 0. && dt.is_finite() && input.load_a.is_finite()) {
            return Err("invalid flyback voltage or sample".into());
        }
        if s.age >= s.period {
            s.age -= s.period;
            if s.reservoir_delta_v >= self.window_v * 0.5 {
                s.enabled = false;
            }
            if !s.enabled && s.reservoir_delta_v <= -self.window_v * 0.5 {
                s.enabled = true;
                s.packets += 1;
            }
            // A bounded period variation models the uncertain timing within
            // a group. It is independent of the receiver and audio analysis.
            s.rng = s.rng.wrapping_mul(1664525).wrapping_add(1013904223);
            let jitter = (s.rng as f64 / 2147483648. - 1.) * self.spread;
            s.period = (1. + jitter) / self.clock_hz;
            s.on = 0.;
            s.release = 0.;
            if s.enabled {
                s.pulses += 1;
                let flux = self.magnetizing_h * self.peak_a;
                s.on = flux / self.rectified_v;
                s.release = flux / (self.turns_ratio * v);
                if s.period < s.on + s.release {
                    return Err("flyback left discontinuous operation".into());
                }
            }
        }
        let switch_v = if s.age < s.on {
            -self.rectified_v
        } else if s.age < s.on + s.release {
            self.turns_ratio * v
        } else {
            0.
        };
        let slew = dt * (self.rectified_v + self.turns_ratio * v) / self.edge_s;
        s.drain += (switch_v - s.drain).clamp(-slew, slew);
        // Integrate the triangular secondary current over the part of this
        // time step spent discharging Lm. Each pulse supplies eta*Lm*Ip²/2.
        let mut charge = 0.;
        if s.release > 0. && s.age + dt > s.on && s.age < s.on + s.release {
            let a = (s.age - s.on).max(0.);
            let b = (s.age + dt - s.on).min(s.release);
            charge = self.efficiency
                * self.turns_ratio
                * self.peak_a
                * (b - a)
                * (1. - (a + b) / (2. * s.release));
        }
        s.reservoir_delta_v += (charge - input.load_a * dt) / self.reservoir_f;
        s.age += dt;
        let now = [s.reservoir_delta_v, s.drain];
        s.drive = std::array::from_fn(|i| now[i] + s.previous[i]);
        s.previous = now;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Inductor;

    fn adapter() -> Flyback {
        Flyback {
            switch: Lead {
                coil: Inductor(0.),
                ohm: 20.,
                volt: 0.,
                losses: vec![],
            },
            rectified_v: 300.,
            output_v: 20.,
            turns_ratio: 4.,
            magnetizing_h: 500e-6,
            peak_a: 0.4,
            efficiency: 0.85,
            reservoir_f: 200e-6,
            window_v: 0.04,
            clock_hz: 60000.,
            spread: 0.1,
            edge_s: 50e-9,
        }
    }

    #[test]
    fn pulse_delivers_stored_energy_to_reservoir() -> Result<()> {
        let p = adapter();
        let mut s = FlybackState {
            reservoir_delta_v: -p.window_v,
            ..Default::default()
        };
        let initial = s.reservoir_delta_v;
        for _ in 0..1000 {
            p.advance(
                &mut s,
                FlybackInput {
                    dt: 1e-8,
                    load_a: 0.,
                },
            )?;
        }
        assert_eq!(s.pulses, 1);
        let energy = (p.output_v + initial) * p.reservoir_f * (s.reservoir_delta_v - initial);
        assert!(
            (energy / (0.5 * p.magnetizing_h * p.peak_a.powi(2) * p.efficiency) - 1.).abs() < 1e-10
        );
        Ok(())
    }

    #[test]
    fn burst_timing_follows_load_and_preserves_state() -> Result<()> {
        let p = adapter();
        let run = |mut s: FlybackState, n, load_a| -> Result<FlybackState> {
            for _ in 0..n {
                p.advance(&mut s, FlybackInput { dt: 5e-8, load_a })?;
            }
            Ok(s)
        };
        let idle = run(Default::default(), 400000, 0.)?;
        assert_eq!((idle.pulses, idle.packets, idle.drive), (0, 0, [0., 0.]));
        let standby = run(Default::default(), 400000, 0.02)?;
        let active = run(Default::default(), 400000, 0.035)?;
        assert!(standby.packets > 0 && standby.packets < active.packets);
        assert!(standby.pulses < active.pulses && active.pulses > active.packets);
        let half = run(Default::default(), 200000, 0.035)?;
        let resumed = run(half, 200000, 0.035)?;
        assert_eq!(active.packets, resumed.packets);
        assert_eq!(active.pulses, resumed.pulses);
        assert_eq!(active.drive, resumed.drive);
        Ok(())
    }
}
