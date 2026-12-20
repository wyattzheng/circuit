//! Supply element state and projection into the same transient solve.
use crate::{
    fixture::{num, text},
    receiver::{Receiver, variable},
};
use circuit_core::{ClockedElement, Result};
use circuit_elements::instruments::{
    Bridge, BridgeInput, BridgeState, Flyback, FlybackInput, FlybackState,
};
use circuit_solver::Stream;

#[derive(Default, Clone)]
pub struct SupplyState {
    pub bridge: BridgeState,
    pub adapter: FlybackState,
}
struct InputDrive<'a> {
    model: &'a Flyback,
    usb: usize,
    primary: usize,
    bias: f64,
}
pub struct SupplyDrive<'a> {
    standby: bool,
    upstream: Option<InputDrive<'a>>,
    bridge: &'a Bridge,
    stream: &'a Stream,
    nodes: [usize; 5],
    dir: [usize; 2],
    dc: [f64; 5],
    coil_h: f64,
    coil_r: f64,
    damping: f64,
    rate: f64,
}
impl<'a> SupplyDrive<'a> {
    pub fn new(r: &'a Receiver, stream: &'a Stream, rate: f64) -> Result<Self> {
        let s = &r.solver;
        if stream.n != s.state().len() || !(rate > 0. && rate.is_finite()) {
            return Err("incompatible supply stream or rate".into());
        }
        let bus = &r.fixture.terminals["power"];
        let bridge = s
            .circuit()
            .get("DP.bridge")
            .and_then(|x| x.feature::<Bridge>())
            .ok_or("missing bridge")?;
        let coil = r.fixture.get("DP.L");
        let index = |key| s.equations().index[&variable(s, text(bus, key))];
        let nodes = ["bus", "coil", "out", "sense", "cap"].map(index);
        let dir = [index("bridge"), index("bus")];
        let dc = nodes.map(|i| s.state()[i]);
        let coil_h = num(coil, "henry");
        let coil_r = num(coil, "ohm");
        let damping = (coil_h / num(bus, "coss")).sqrt();
        let upstream = if let Some(e) = s.circuit().get("PD.switch") {
            let usb = index("usb");
            Some(InputDrive {
                model: e.feature::<Flyback>().ok_or("missing flyback")?,
                usb,
                primary: s.equations().index[&variable(s, "PD.switch")],
                bias: s.state()[usb],
            })
        } else {
            None
        };
        Ok(Self {
            standby: bus["standby"] == true,
            upstream,
            bridge,
            stream,
            nodes,
            dir,
            dc,
            coil_h,
            coil_r,
            damping,
            rate,
        })
    }
    pub fn initial_duty(&self) -> f64 {
        self.bridge.package.volt / self.dc[0]
    }
    pub fn advance(&self, state: &mut SupplyState, x: &[f64], a: &mut [f64]) -> Result<()> {
        if x.len() != self.stream.n || a.len() != self.stream.n {
            return Err("invalid supply step dimensions".into());
        }
        if let Some(pd) = &self.upstream {
            // The USB branch reference points into the source, so load is negative.
            pd.model.advance(
                &mut state.adapter,
                FlybackInput {
                    dt: 1. / self.rate,
                    load_a: -(pd.bias + x[pd.usb]),
                },
            )?;
            let [usb, primary] = state.adapter.drive;
            for (v, row) in a.iter_mut().zip(self.stream.k.chunks_exact(self.stream.n)) {
                *v -= row[pd.usb] * usb + row[pd.primary] * primary;
            }
        }
        if self.standby {
            return Ok(());
        }
        self.bridge.advance(
            &mut state.bridge,
            BridgeInput {
                rate: self.rate,
                nodes: std::array::from_fn(|k| self.dc[k] + x[self.nodes[k]]),
                coil_h: self.coil_h,
                coil_r: self.coil_r,
                damping: self.damping,
                light_load: self.dc[3] < 0.02,
            },
        )?;
        for (v, row) in a.iter_mut().zip(self.stream.k.chunks_exact(self.stream.n)) {
            *v += -row[self.dir[0]] * state.bridge.drive[0]
                - row[self.dir[1]] * state.bridge.drive[1];
        }
        Ok(())
    }
}
