//! Tapped 42IF10x family. Pin 1 is private. The external load and the
//! secondary / resonance-only jumper belong to the surrounding receiver.
use crate::{Capacitor, Inductor, MutualInductance, ParasiticCapacitor, Winding};
use circuit_core::{Assembly, Circuit, Result};

pub const IF_HZ: f64 = 455_000.;
pub const IF_PORTS: [&str; 4] = ["tap", "cold", "out", "return"];

#[derive(Clone, Copy, Debug)]
pub struct IfTransformer {
    pub part: &'static str,
    pub turns: [u32; 3],
    pub q0: f64,
    pub q: f64,
    pub henry: f64,
    pub farad: f64,
    pub k: f64,
    pub primary_k: f64,
    pub stray: f64,
    pub secondary_c: f64,
}
impl IfTransformer {
    /// The final can uses the detector winding. Coupling, stray capacitance
    /// and loss distribution retain the AM-Bench modelling assumptions.
    pub fn stage(stage: usize, count: usize, quality: f64) -> Result<Self> {
        if !(1..=3).contains(&count)
            || !(1..=count).contains(&stage)
            || !(quality.is_finite() && quality > 0.)
        {
            return Err("invalid IF stage or quality".into());
        }
        let (part, turns, q0) = match (stage, stage == count) {
            (_, true) => ("42IF103", [103, 50, 27], 75.),
            (1, false) => ("42IF101", [70, 87, 7], 80.),
            _ => ("42IF102", [98, 57, 7], 80.),
        };
        Ok(Self {
            part,
            turns,
            q0,
            q: q0 * quality / 76.,
            henry: 680e-6,
            farad: 180e-12,
            k: 0.92,
            primary_k: 0.998,
            stray: 1e-12,
            secondary_c: 2e-12,
        })
    }

    pub fn circuit(&self) -> Result<Circuit> {
        let [a, b, c] = self.turns.map(f64::from);
        let alpha = self.primary_k;
        // Positive determinant of the normalized three-winding matrix.
        if ![
            a,
            b,
            c,
            self.q,
            self.henry,
            self.farad,
            self.stray,
            self.secondary_c,
        ]
        .iter()
        .all(|v| v.is_finite() && *v > 0.)
            || !(alpha > 0. && alpha < 1. && self.k >= 0. && self.k * self.k < (1. + alpha) / 2.)
        {
            return Err("invalid IF transformer parameters".into());
        }
        let scale = self.henry / (a * a + b * b + 2. * alpha * a * b);
        let loss = std::f64::consts::TAU * IF_HZ * self.henry / (self.q * (a + b));
        let winding = |n: f64| Winding {
            coil: Inductor(scale * n * n),
            ohms: loss * n,
        };
        let mut t = Circuit::new();
        t.add("L12", winding(a), ["top", "tap"])?;
        t.add("L23", winding(b), ["tap", "cold"])?;
        t.add("L46", winding(c), ["out", "return"])?;
        t.add(
            "Mpp",
            MutualInductance(alpha * scale * a * b),
            ["L12", "L23"],
        )?;
        t.add(
            "M12s",
            MutualInductance(self.k * scale * a * c),
            ["L12", "L46"],
        )?;
        t.add(
            "M23s",
            MutualInductance(self.k * scale * b * c),
            ["L23", "L46"],
        )?;
        t.add("C", Capacitor(self.farad), ["top", "cold"])?;
        t.add(
            "Cps",
            ParasiticCapacitor {
                capacitor: Capacitor(self.stray),
                origin: "中周绕组间",
            },
            ["top", "out"],
        )?;
        t.add(
            "Cs",
            ParasiticCapacitor {
                capacitor: Capacitor(self.secondary_c),
                origin: "中周次级分布",
            },
            ["out", "return"],
        )?;
        Ok(t)
    }
    pub fn into_element(self) -> Result<Assembly> {
        self.circuit()?.into_element(IF_PORTS)
    }
}
