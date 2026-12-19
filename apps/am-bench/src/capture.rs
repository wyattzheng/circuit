use crate::{fixture::*, instruments::*, receiver::*, signals::*};
use circuit_core::{ClockedElement, Result};
use circuit_elements::instruments::{Adc, Record};
use circuit_elements::instruments::{Bridge, BridgeInput, BridgeState};
use circuit_solver::{Stream, mul};
pub struct Capture {
    pub receiver: Receiver,
    pub seq: usize,
    stream: Stream,
    obs: Vec<f64>,
    bias: Vec<f64>,
    ctrl: BridgeState,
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
        let receiver = Receiver::new(config)?;
        let s = &receiver.solver;
        if s.rightmost_pole()? > 0. {
            return Err("检测到不稳定极点，请检查反馈与接线".into());
        }
        let f = &receiver.fixture;
        let stream = receiver.stream()?;
        let t = &f.terminals;
        let d = &t["detector"];
        let tip = t["scope"]["tips"][f.tap].as_str().unwrap();
        let mut obs = vec![];
        for (a, b) in [
            (tip, "guard"),
            ("bnc", "guard"),
            ("lcdV", "guard"),
            (text(d, "output"), text(d, "ground")),
            ("HP/kPa", "0"),
        ] {
            obs.extend(row(s, a, b))
        }
        for name in names(&t["power"]["monitor"]) {
            obs.extend(row(s, name, "0"))
        }
        let bias = mul(&obs, s.state());
        let adc = converter(f)?;
        Ok(Self {
            receiver,
            seq: 0,
            stream,
            obs,
            bias,
            ctrl: BridgeState::default(),
            state: vec![],
            tail: vec![],
            adc,
            displays: Displays::new()?,
            record: None,
            traces: vec![],
            cells: config.cells,
        })
    }
    fn solve(&self, q: &Excitation) -> Result<(Vec<f64>, BridgeState)> {
        let mut state = self.ctrl.clone();
        if self.cells {
            return Ok((
                self.stream
                    .run(&q.rhs, &q.lo, BLOCK, &self.obs, &self.state, |_, _, _| {
                        Ok(())
                    })?,
                state,
            ));
        }
        let r = &self.receiver;
        let s = &r.solver;
        let bus = &r.fixture.terminals["power"];
        let d = s
            .circuit()
            .get("DP.bridge")
            .and_then(|x| x.feature::<Bridge>())
            .ok_or("missing bridge")?;
        let coil = r.fixture.get("DP.L");
        let index = |key| s.equations().index[&variable(s, text(bus, key))];
        let nodes = ["bus", "coil", "out", "sense", "cap"].map(index);
        let dir = [index("bridge"), index("bus")];
        let dc = nodes.map(|i| s.state()[i]);
        if self.seq == 0 {
            state.duty = d.package.volt / dc[0]
        }
        let coil_h = num(coil, "henry");
        let coil_r = num(coil, "ohm");
        let damping = (coil_h / num(bus, "coss")).sqrt();
        let signals =
            self.stream
                .run(&q.rhs, &q.lo, BLOCK, &self.obs, &self.state, |_, x, a| {
                    d.advance(
                        &mut state,
                        BridgeInput {
                            rate: RATE,
                            nodes: std::array::from_fn(|k| dc[k] + x[nodes[k]]),
                            coil_h,
                            coil_r,
                            damping,
                            light_load: dc[3] < 0.02,
                        },
                    )?;
                    for (v, row) in a.iter_mut().zip(self.stream.k.chunks_exact(self.stream.n)) {
                        *v += -row[dir[0]] * state.drive[0] - row[dir[1]] * state.drive[1]
                    }
                    Ok(())
                })?;
        Ok((signals, state))
    }
    fn sample(&self, x: &[f64], trial: bool, cc: bool) -> Result<(Record, Displays)> {
        let bnc = &x[BLOCK..2 * BLOCK];
        let rail = &x[2 * BLOCK..3 * BLOCK];
        let adc = self.adc.convert(
            bnc,
            rail,
            RATE,
            0.02,
            8,
            self.seq as u32,
            self.record.as_ref().map(|r| &r.next),
        )?;
        let mut displays = if trial {
            Displays::new()?
        } else {
            self.displays.clone()
        };

        let power = &x[5 * BLOCK..self.bias.len() * BLOCK];
        let vdd = self.bias[2]
            + if trial {
                0.
            } else {
                rail.iter().sum::<f64>() / BLOCK as f64
            };
        displays.measure(
            &self.receiver.fixture,
            &adc.codes,
            vdd,
            power,
            &self.bias[5..],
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
                let t = ((i + BLOCK + self.seq * BLOCK) as f64 - q.lo.len() as f64) / RATE;
                let x = q.ramp[i]
                    * match key {
                        "ADC" => a.power[i % BLOCK],
                        "AFE" => a.kick[i % BLOCK],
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
            let (a, d) = self.sample(&trial, true, control.limited)?;
            self.loads(&mut q, &a, &d)
        }
        let (mut x, ctrl) = self.solve(&q)?;
        let (adc, displays) = self.sample(&x, false, ctrl.limited)?;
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
        let mut out = Vec::new();
        for v in [
            r.cv,
            r.gain()?,
            self.seq as f64,
            d.vdd,
            d.meter[0],
            d.meter[1],
            d.meter[2],
            if self.cells {
                0.
            } else {
                self.bias[13]
                    + self.traces[13 * BLOCK..14 * BLOCK].iter().sum::<f64>() / BLOCK as f64
            },
            if self.cells {
                0.
            } else {
                f64::from(self.ctrl.limited)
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
