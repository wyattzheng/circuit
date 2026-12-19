use crate::Settings;
use circuit_core::{Circuit, Result, Var};
use circuit_solver::{Solver, Window};

pub struct Frame {
    pub locations: std::collections::BTreeMap<String, circuit_core::Point>,
    pub revision: u32,
    pub settings: Settings,
    pub connected: bool,
    pub volts: f64,
    pub amps: f64,
    pub supply: f64,
    pub seconds: f64,
    pub trace: Vec<f64>,
}

struct Session {
    root: Circuit,
    solver: Solver,
    frame: Frame,
}

#[derive(Default)]
pub struct Kernel {
    active: Option<Session>,
}

impl Kernel {
    pub fn frame(&self) -> Option<&Frame> {
        self.active.as_ref().map(|s| &s.frame)
    }
    pub fn root(&self) -> Option<&Circuit> {
        self.active.as_ref().map(|s| &s.root)
    }
    pub fn solver(&self) -> Option<&Solver> {
        self.active.as_ref().map(|s| &s.solver)
    }

    /// A new placement is a new power-on experiment. Never mix old and new readings.
    pub fn apply(&mut self, revision: u32, settings: Settings) -> Result<&Frame> {
        if self.frame().is_some_and(|f| revision <= f.revision) {
            return Err("stale revision".into());
        }
        let root = settings.build()?;
        let mut solver = Solver::compile(&root)?;
        let connected = solver.circuit().parts().iter().any(|p| {
            p.origin
                .as_ref()
                .is_some_and(|o| o.rule == "contact" && o.participants == ["blue", "50b"])
        });
        let volts = solver.voltage("out", "0")?;
        let supply = solver.voltage("positive", "0")?;
        let amps = -solver.value(&Var::Current("supply".into()))?;
        solver.start_from_rest();
        let samples = solver.advance(
            Window {
                dt: 1e-6,
                source: "supply",
                samples: &[0.; 5000],
            },
            &Var::voltage("out"),
        )?;
        let trace = std::iter::once(0.)
            .chain(samples.into_iter().skip(19).step_by(20))
            .collect();
        let frame = Frame {
            locations: solver
                .circuit()
                .parts()
                .iter()
                .map(|p| (p.id.clone(), p.at))
                .collect(),
            revision,
            settings,
            connected,
            volts,
            amps,
            supply,
            seconds: solver.time(),
            trace,
        };
        self.active = Some(Session {
            root,
            solver,
            frame,
        });
        Ok(self.frame().unwrap())
    }
}
