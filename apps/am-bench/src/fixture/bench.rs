//! Installed parts for the rewound S9018 workbench. Choose an existing board layout
//! before placing the probe, generating interactions or compiling the circuit.
use super::{Configuration, Fixture, Result, json, text};

/// Physical controls for the measured fixture. No capacitances or AC sources
/// are specified here. The chosen lead routes are part of the field solve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BenchWiring {
    pub spacing_mm: f64,
    pub extension: bool,
    pub collector_lead: bool,
    // The earlier RF startup tests had neither the detector nor a frame clip.
    pub(super) rf_test: bool,
}
impl Default for BenchWiring {
    fn default() -> Self {
        Self {
            spacing_mm: 50.,
            extension: false,
            collector_lead: false,
            rf_test: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum S9018Bench {
    Pair,
    Triple,
}

impl S9018Bench {
    pub fn index(self) -> usize {
        match self {
            Self::Pair => 0,
            Self::Triple => 3,
        }
    }
    pub fn for_index(index: usize) -> Result<Self> {
        match index {
            0 => Ok(Self::Pair),
            3 => Ok(Self::Triple),
            _ => Err("unsupported bench layout".into()),
        }
    }
    fn taps(self, rf_test: bool) -> &'static [usize] {
        match (self, rf_test) {
            (Self::Pair, true) => &[1, 2],
            (Self::Triple, true) => &[1, 2, 5],
            (Self::Pair, false) => &[1, 2, 4],
            (Self::Triple, false) => &[1, 2, 5, 4],
        }
    }
    pub fn configuration(self, mm: f64, tap: usize) -> Result<Configuration> {
        if self == Self::Triple {
            return self.dp100_configuration(mm, tap);
        }
        let mut c = self.setup(mm, tap, false)?;
        c.cells = true;
        c.changes.retain(|id, _| !id.starts_with("DP."));
        c.changes.insert("CV".into(), 124e-12);
        Ok(c)
    }

    /// The original supply-interference experiment uses the frame clip.
    pub(crate) fn dp100_configuration(self, mm: f64, tap: usize) -> Result<Configuration> {
        let mut c = self.setup(mm, tap, false)?;
        // Dial setting from the loaded 810 kHz calibration, in farads.
        c.changes.insert("CV".into(), 86.014e-12);
        Ok(c)
    }
    /// Reproduce the earlier unloaded lead-spacing sweeps explicitly.
    pub fn rf_test(self, mm: f64, tap: usize) -> Result<Configuration> {
        self.setup(mm, tap, true)
    }
    fn setup(self, mm: f64, tap: usize, rf_test: bool) -> Result<Configuration> {
        if !self.taps(rf_test).contains(&tap) {
            return Err("collector is absent from this layout".into());
        }
        let mut cfg = Configuration::measured_s9018()?;
        cfg.index = self.index();
        cfg.tap = Some(tap);
        // The signed feed field now comes from a routed supply loop.
        for id in ["CB3", "cx_open", "feed_projection"] {
            cfg.changes.remove(id);
        }
        if self == Self::Pair {
            for id in ["QX", "RX", "RBX", "CX"] {
                cfg.changes.remove(id);
            }
        }
        cfg.wiring = Some(BenchWiring {
            spacing_mm: mm,
            extension: rf_test,
            collector_lead: rf_test,
            rf_test,
        });
        Ok(cfg)
    }

    pub(super) fn install(self, f: &mut Fixture, config: &Configuration) -> Result<()> {
        let (link, legs, description) = match self {
            Self::Pair => ("C2", ["pin.Cin20", "pin.Cin21"], "Q1.C ↔ Q2.B"),
            Self::Triple => ("CX", ["pin.Cin30", "pin.Cin31"], "Q2.C ↔ Q3.B"),
        };
        let rf_test = config.wiring.ok_or("missing bench wiring")?.rf_test;
        if !self.taps(rf_test).contains(&f.tap) || config.changes.get("unloaded") != Some(&1.) {
            return Err("invalid RF workbench wiring".into());
        }
        // Remove the capacitor body and its two leads. The jumper sharing the
        // display key stays in both the field and the circuit.
        if config.changes.get("link_open") == Some(&1.)
            || (self == Self::Triple && config.changes.get("cx_open") == Some(&1.))
        {
            f.parts.retain(|p| {
                let id = text(p, "ref");
                id != link && !legs.contains(&id)
            });
            f.view["parts"]
                .as_array_mut()
                .ok_or("missing scene")?
                .retain(|o| !(o["userData"]["key"] == link && o["type"] == "group"));
        }
        // This layout has supply/lead modes above the ADC Nyquist frequency.
        // The integration clock is independent of the ADC clock.
        f.terminals["transient"] = json!({"stepsPerSample":4});
        f.terminals["scope"]["tipDiv"] = json!(if f.tap == 5 { 2.0 } else { 0.5 });
        if !rf_test {
            let scope = &mut f.terminals["scope"];
            scope["tips"][4] = json!("bench_output");
            scope["labels"][4] = json!("2AP10 OUT");
            if f.tap == 4 {
                for p in &mut f.parts {
                    if matches!(text(p, "ref"), "R.probe" | "C.comp" | "C.tip" | "pin.probe") {
                        p["pins"][0] = json!("bench_output");
                    }
                }
            }
        }
        let scope = &f.terminals["scope"];
        let taps: Vec<_> = self
            .taps(rf_test)
            .iter()
            .map(|&i| json!([i, scope["labels"][i]]))
            .collect();
        f.view["bench"] = json!({"taps":taps, "link":link, "connection":description,
            "cells": config.cells, "connected": f.parts.iter().any(|p|p["ref"]==link)});

        // Empty sockets remain floating conductors in the electrostatic mesh.
        // Remove the absent detector, amplifier, speaker load and their leads,
        // including the amplifier's independent supply current.
        f.parts.retain_mut(|p| {
            let id = text(p, "ref");
            if matches!(id, "strip.50a" | "strip.54a" | "strip.58a") {
                p["pins"] = json!([]);
                return true;
            }
            !matches!(
                id,
                "R6" | "R7"
                    | "C4"
                    | "D1"
                    | "D1.Rs"
                    | "D1.Cj"
                    | "D1.leak"
                    | "pin.D10"
                    | "pin.D11"
                    | "pin.R60"
                    | "pin.R61"
                    | "pin.C40"
                    | "pin.C41"
                    | "pin.anode"
                    | "pin.cathode"
                    | "I.af"
                    | "HP"
            ) && !p["pins"].as_array().is_some_and(|pins| {
                pins.iter()
                    .any(|node| node.as_str().is_some_and(|s| s.starts_with("audio/")))
            })
        });
        let terminals = f.terminals.as_object_mut().ok_or("missing terminals")?;
        terminals.remove("detector");
        terminals.remove("phone");
        Ok(())
    }
}
