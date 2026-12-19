use crate::Lead;
use circuit_core::{ClockedElement, Element, Result, Stamp, Var};

/// A synchronous buck half bridge, including package impedance and gate slew.
pub struct Bridge {
    pub package: Lead,
    pub frequency: f64,
    pub edge: f64,
    pub set_v: f64,
    pub limit: f64,
    pub hysteresis: f64,
}
impl Element for Bridge {
    fn ports(&self) -> usize {
        2
    }
    fn features(&self) -> Vec<&dyn std::any::Any> {
        vec![self, &self.package, &self.package.coil]
    }
    fn stamp(&self, id: &str, p: &[Var], s: &mut dyn Stamp) -> Result<()> {
        self.package.stamp(id, p, s)
    }
}
#[derive(Default, Clone)]
pub struct BridgeState {
    pub duty: f64,
    pub limited: bool,
    pub drive: [f64; 2],
    last: [f64; 2],
    phase: f64,
    sums: [f64; 4],
    samples: f64,
    ticks: u64,
    enabled: bool,
    switch: u8,
    remaining: f64,
    gate: f64,
    active: f64,
}
pub struct BridgeInput {
    pub rate: f64,
    pub nodes: [f64; 5],
    pub coil_h: f64,
    pub coil_r: f64,
    pub damping: f64,
    pub light_load: bool,
}
impl ClockedElement for Bridge {
    type State = BridgeState;
    type Input<'a> = BridgeInput;
    fn advance(&self, s: &mut BridgeState, x: BridgeInput) -> Result<()> {
        let [bus, i, v, io, vc] = x.nodes;
        let (fs, f, l) = (x.rate, self.frequency, x.coil_h);
        let dt = 1. / fs;
        s.ticks += 1;
        let (voltage, input) = if self.hysteresis > 0. && x.light_load {
            s.phase += f * dt;
            if s.phase >= 1. - 1e-12 {
                s.phase = (s.phase - 1.).max(0.);
                if vc >= self.set_v + self.hysteresis / 2. {
                    s.enabled = false
                }
                if vc <= self.set_v - self.hysteresis / 2. {
                    s.enabled = true
                }
                if s.enabled && s.switch == 0 {
                    s.switch = 1;
                    s.remaining = (0.82 * v / (bus * f)).min(0.24 * l / (bus - v).max(0.01));
                }
            }
            if s.switch == 1 && (s.remaining <= 0. || i >= 0.24) {
                s.switch = 2
            }
            if s.switch == 2 && i <= v * (self.edge / 2. + dt) / l {
                s.switch = 0
            }
            let neutral = ((v + 0.01 * io) / bus).clamp(0., 1.);
            let target = match s.switch {
                1 => 1.,
                2 => 0.,
                _ => neutral,
            };
            if s.ticks == 1 {
                s.gate = neutral
            }
            s.gate += (target - s.gate).clamp(-dt / self.edge, dt / self.edge);
            if s.switch == 1 {
                s.remaining -= dt
            }
            let idle = s.switch == 0 && (s.gate - neutral).abs() < 1e-9;
            let voltage = (s.gate * bus - if idle { x.damping * i } else { 0. })
                .clamp(-0.65, bus.max(0.) + 0.65)
                - self.package.volt;
            let input = if s.switch == 0 {
                0.
            } else {
                s.gate * i.max(0.)
            };
            if input > 0. {
                s.active += s.gate
            }
            s.duty = s.active / s.ticks as f64;
            (voltage, input)
        } else {
            for (a, v) in s.sums.iter_mut().zip([bus, i, v, io]) {
                *a += v
            }
            s.samples += 1.;
            s.phase += f / fs;
            if s.phase >= 1. - 1e-12 {
                s.phase = (s.phase - 1.).max(0.);
                let [supply, amp, mean, load] = s.sums.map(|x| x / s.samples);
                let request = load + 1.2 * (self.set_v - mean);
                s.limited = request > self.limit;
                let target = request.clamp(-0.1, self.limit) + mean / 40000.;
                let effort = mean
                    + 0.01 * load
                    + (x.coil_r + self.package.ohm) * amp
                    + 0.42 * l * f * (target - amp);
                s.duty = (effort / supply.max(1.)).clamp(0.025, 0.975);
                s.samples = 0.;
                s.sums.fill(0.);
            }
            let width = (self.edge * f).min(s.duty).min(1. - s.duty);
            let gate = (0.5 + (0.5 * s.duty - (s.phase - 0.5).abs()) / width).clamp(0., 1.);
            let ramp = (s.ticks as f64 / (fs * 0.00006)).min(1.);
            ((gate * bus - self.package.volt) * ramp, gate * i * ramp)
        };
        s.drive = [voltage + s.last[0], input + s.last[1]];
        s.last = [voltage, input];
        Ok(())
    }
}
