use crate::supply::SupplyDrive;
use crate::supply::SupplyState;
use crate::{fixture::*, instruments::*, receiver::*, signals::*};
use circuit_core::Result;
use circuit_elements::instruments::{Adc, Record};
use circuit_solver::{Stream, mul};
pub struct Capture {
    pub receiver: Receiver,
    pub seq: usize,
    stream: Stream,
    grid: Grid,
    obs: Vec<f64>,
    bias: Vec<f64>,
    power_offset: usize,
    ctrl: SupplyState,
    state: Vec<f64>,
    tail: Vec<f64>,
    adc: Adc,
    pub displays: Displays,
    pub record: Option<Record>,
    pub traces: Vec<f64>,
    pub cells: bool,
}
impl Capture {
    pub fn new(config: &Configuration) -> Result<Self> {
        Self::from_receiver(Receiver::new(config)?)
    }
    pub fn from_receiver(receiver: Receiver) -> Result<Self> {
        let s = &receiver.solver;
        // A positive small-signal pole permits startup. Let the nonlinear
        // transient find the limit cycle. Stream rejects non-finite states
        // and failed Newton iterations before a frame can be committed.
        let f = &receiver.fixture;
        let cells = !f.terminals["power"]["bridge"].is_string();
        let grid = Grid::new(f)?;
        let stream = receiver.stream()?;
        let t = &f.terminals;
        let tip = f.probe_node();
        let mut obs = vec![];
        for (a, b) in [(tip, "guard"), ("bnc", "guard"), ("lcdV", "guard")] {
            obs.extend(row(s, a, b))
        }
        if let Some(d) = t.get("detector") {
            obs.extend(row(s, text(d, "output"), text(d, "ground")));
        }
        if let Some(hp) = t.get("phone") {
            obs.extend(row(s, text(hp, "pressure"), "0"));
        }
        let power_offset = obs.len() / s.state().len();
        for name in names(&t["power"]["monitor"]) {
            obs.extend(row(s, name, "0"))
        }
        let bias = mul(&obs, s.state());
        let adc = converter(f)?;
        let displays = Displays::new(f)?;
        Ok(Self {
            receiver,
            seq: 0,
            stream,
            grid,
            obs,
            bias,
            power_offset,
            ctrl: SupplyState::default(),
            state: vec![],
            tail: vec![],
            adc,
            displays,
            record: None,
            traces: vec![],
            cells,
        })
    }
    fn solve(&self, q: &Excitation) -> Result<(Vec<f64>, SupplyState)> {
        let (mut x, ctrl) = self.integrate(q)?;
        self.grid.samples(&mut x, self.bias.len());
        Ok((x, ctrl))
    }
    fn integrate(&self, q: &Excitation) -> Result<(Vec<f64>, SupplyState)> {
        let mut state = self.ctrl.clone();
        if self.cells {
            return Ok((
                self.stream.run(
                    &q.rhs,
                    &q.lo,
                    self.grid.steps,
                    &self.obs,
                    &self.state,
                    |_, _, _| Ok(()),
                )?,
                state,
            ));
        }
        let drive = SupplyDrive::new(&self.receiver, &self.stream, self.grid.rate)?;
        if self.seq == 0 {
            state.bridge.duty = drive.initial_duty();
        }
        let signals = self.stream.run(
            &q.rhs,
            &q.lo,
            self.grid.steps,
            &self.obs,
            &self.state,
            |_, x, a| drive.advance(&mut state, x, a),
        )?;
        Ok((signals, state))
    }
    fn sample(&self, x: &[f64], trial: bool, cc: bool) -> Result<(Record, Displays)> {
        let bnc = &x[BLOCK..2 * BLOCK];
        let rail = &x[2 * BLOCK..3 * BLOCK];
        let adc = self.adc.convert(
            bnc,
            rail,
            RATE,
            self.displays.memory.tip_div / 10.,
            8,
            self.seq as u32,
            self.record.as_ref().map(|r| &r.next),
        )?;
        let mut displays = self.displays.clone();
        displays.memory.push(self.seq + 1, &adc.codes);

        let power = &x[self.power_offset * BLOCK..self.bias.len() * BLOCK];
        let vdd = self.bias[2]
            + if trial {
                0.
            } else {
                rail.iter().sum::<f64>() / BLOCK as f64
            };
        displays.measure(
            &self.receiver.fixture,
            vdd,
            power,
            &self.bias[self.power_offset..],
            cc,
            trial,
        )?;
        Ok((adc, displays))
    }
    fn loads(&self, q: &mut Excitation, a: &Record, d: &Displays) {
        let stream = &self.stream;
        let eq = self.receiver.solver.equations();
        for key in ["I.scan", "DP.row", "ADC", "AFE"] {
            let Some(dir) = eq.drives.get(key) else {
                continue;
            };
            let v = mul(&stream.k, dir);
            let mut last = 0.;
            for (i, chunk) in q.rhs.chunks_exact_mut(stream.n).enumerate() {
                let t = ((i + (self.seq + 1) * self.grid.steps) as f64 - q.lo.len() as f64)
                    / self.grid.rate;
                let x = q.ramp[i]
                    * match key {
                        "ADC" => a.power[(i / self.grid.stride) % BLOCK],
                        "AFE" => a.kick[(i / self.grid.stride) % BLOCK],
                        "DP.row" => scan_current(&d.supply.row_pc, t),
                        _ => scan_current(&d.scope.row_pc, t),
                    };
                for (z, y) in chunk.iter_mut().zip(&v) {
                    *z += y * (last + x)
                }
                last = x;
            }
            for (x, y) in q.tail.iter_mut().zip(v) {
                *x += y * last
            }
        }
    }
    pub fn advance(&mut self) -> Result<()> {
        let mut q = Excitation::new(&self.receiver, &self.stream, self.seq, &self.tail)?;
        if let Some(record) = self.record.as_ref() {
            self.loads(&mut q, record, &self.displays)
        } else {
            let (trial, control) = self.solve(&q)?;
            let (a, d) = self.sample(&trial, true, control.bridge.limited)?;
            self.loads(&mut q, &a, &d)
        }
        let (mut x, ctrl) = self.solve(&q)?;
        let (adc, displays) = self.sample(&x, false, ctrl.bridge.limited)?;
        let state = x.split_off(BLOCK * self.bias.len());
        self.seq += 1;
        self.record = Some(adc);
        self.displays = displays;
        self.traces = x;
        self.ctrl = ctrl;
        self.state = state;
        self.tail = q.tail;
        Ok(())
    }
}
impl Capture {
    pub fn packet(&self) -> Result<Vec<u8>> {
        let d = &self.displays;
        let r = &self.receiver;
        // A cell pack has no DP100 display. Report the solved operating
        // point at the pack terminals, with delivered current positive.
        let [vin, volts, amps] = if self.cells {
            let power = &r.fixture.terminals["power"];
            let last = power["cells"]
                .as_array()
                .and_then(|cells| cells.last())
                .and_then(|id| id.as_str())
                .ok_or("missing battery")?;
            [
                0.,
                r.solver.value(&variable(&r.solver, text(power, "out")))?,
                -r.solver.value(&variable(&r.solver, last))?,
            ]
        } else {
            d.meter
        };
        let mut out = Vec::new();
        for v in [
            r.cv,
            r.gain()?,
            self.seq as f64,
            d.vdd,
            vin,
            volts,
            amps,
            if self.cells {
                0.
            } else {
                let i = self.power_offset + 8;
                self.bias[i]
                    + self.traces[i * BLOCK..(i + 1) * BLOCK].iter().sum::<f64>() / BLOCK as f64
            },
            if self.cells {
                0.
            } else {
                f64::from(self.ctrl.bridge.limited)
            },
            r.solver.voltage("c1", "0")?,
            r.solver.voltage("c2", "0")?,
        ] {
            out.extend(v.to_le_bytes())
        }
        for &code in &self.record.as_ref().ok_or("no completed capture")?.codes {
            out.extend(code.to_le_bytes())
        }
        out.extend(&d.supply.rgba);
        Ok(out)
    }
}
