use crate::{fixture::*, hardware::*, signals::*};
use circuit_core::{ClockedElement, Result};
use circuit_elements::instruments::*;
use serde_json::Value;
pub mod scope;
use scope::ScopeMemory;

pub fn converter(f: &Fixture) -> Result<Adc> {
    let part = |name: &str| {
        f.parts
            .iter()
            .find(|p| p["ref"] == name)
            .ok_or_else(|| format!("missing {name}"))
    };
    let wire = |a: &str, i: usize, b: &str, j: usize| -> Result<()> {
        if part(a)?["pins"][i] != part(b)?["pins"][j] {
            return Err(format!("disconnected {a} or {b}"));
        }
        Ok(())
    };
    for (a, i, b, j) in [
        ("AFE", 2, "S.H", 0),
        ("S.H", 1, "CLK", 0),
        ("VREF", 2, "ADC", 4),
        ("S.H", 2, "ADC", 3),
        ("ADC", 2, "TRIG", 0),
        ("ADC", 2, "RAM", 0),
        ("TRIG", 1, "RAM", 1),
        ("RAM", 2, "GPU", 0),
        ("GPU", 1, "TFT", 2),
        ("BL", 2, "TFT", 4),
        ("TFT", 3, "I.scan", 2),
    ] {
        wire(a, i, b, j)?
    }
    let mut stages = vec![];
    let mut prev = String::from("S.H");
    for i in 1..=12 {
        let [cmp, dac, amp, reg] = ["CMP", "DAC", "AMP", "REG"].map(|k| format!("{k}{i}"));
        wire(&cmp, 0, &prev, if i == 1 { 2 } else { 3 })?;
        wire(&cmp, 0, &amp, 0)?;
        wire(&cmp, 1, &dac, 0)?;
        wire(&dac, 1, "VREF", 2)?;
        wire(&dac, 2, &amp, 1)?;
        wire(&amp, 2, &reg, 0)?;
        wire(&reg, 1, &cmp, 1)?;
        wire(&reg, 2, "CLK", 0)?;
        stages.push(Stage {
            threshold: num(f.get(&cmp), "threshold_uv") * 1e-6,
            trim: num(f.get(&dac), "trim_ppm") * 1e-6,
            gain: num(f.get(&amp), "gain"),
            limit: num(f.get(&amp), "limit_v"),
            register: num(f.get(&reg), "gain"),
        });
        prev = reg;
    }
    wire(&prev, 3, "ADC", 5)?;
    let param = |key: &str| {
        ["ADC", "AFE", "S.H", "CLK", "VREF"]
            .iter()
            .find_map(|r| f.get(r)[key].as_f64())
            .unwrap()
    };
    Ok(Adc {
        bandwidth: param("bandwidth_mhz") * 1e6,
        density: param("density_nv") * 1e-9,
        driver: param("driver_ohm"),
        reverse: param("reverse_ff") * 1e-15,
        cap: param("sample_pf") * 1e-12,
        switch: param("switch_ohm"),
        leak: param("leak_mohm") * 1e6,
        feed: param("feed_ff") * 1e-15,
        temp: param("temp_k"),
        nominal: param("nominal_v"),
        impedance: param("source_ohm"),
        bypass: param("bypass_nf") * 1e-9,
        line_gain: param("line_gain"),
        logic: param("logic_v"),
        jitter: param("jitter_ps") * 1e-12,
        duty: param("duty"),
        clock_cap: param("clock_pf") * 1e-12,
        bit_cap: param("bit_pf") * 1e-12,
        dac_cap: param("dac_pf") * 1e-12,
        offset: param("offset_uv") * 1e-6,
        trim: param("dac_ppm") * 1e-6,
        settle: param("settle"),
        stages,
    })
}
fn panel(tft: &Value, lamp: &Value, vdd: f64) -> PanelSettings {
    PanelSettings {
        vdd,
        lamp_v: vdd,
        hz: num(tft, "hz"),
        pf: num(tft, "pf"),
        leak_tohm: num(tft, "leak"),
        response_ms: num(tft, "response"),
        on_kohm: num(tft, "ron"),
        lamp: Backlight {
            current: num(lamp, "current_a"),
            vf: num(lamp, "vf"),
            slope: num(lamp, "slope_ohm"),
            knee: num(lamp, "knee"),
        },
        duty: 1.,
    }
}
#[derive(Clone)]
pub struct Displays {
    pub scope: PanelState,
    pub fft: Option<SpectrumView>,
    pub memory: ScopeMemory,
    pub supply: PanelState,
    pub words: Vec<u16>,
    pub meter: [f64; 3],
    pub vdd: f64,
}
impl Displays {
    pub fn new(f: &Fixture) -> Result<Self> {
        Ok(Self {
            scope: PanelState::new(SCOPE.surface)?,
            fft: None,
            memory: ScopeMemory::for_fixture(f),
            supply: PanelState::new(SUPPLY.surface)?,
            words: vec![],
            meter: [0.; 3],
            vdd: 0.,
        })
    }
    pub fn measure(
        &mut self,
        f: &Fixture,
        rail: f64,
        power: &[f64],
        bias: &[f64],
        cc: bool,
        trial: bool,
    ) -> Result<()> {
        self.vdd = rail;
        let settings = panel(f.get("TFT"), f.get("BL"), rail);
        let name = f.terminals["scope"]["labels"][f.tap].as_str().unwrap();
        let codes = self.memory.latest();
        if let Some(view) = self.fft {
            let words = spectrum_words(&self.memory.spectrum()?, view, name);
            // Keep scanning the preceding frame while this record fills RAM.
            let first = self.words.is_empty();
            SCOPE.advance(
                &mut self.scope,
                PanelDrive {
                    settings,
                    words: if first { &words } else { &self.words },
                    scan: if first {
                        Scan::Warm(12)
                    } else {
                        Scan::Elapsed(BLOCK as f64 / RATE)
                    },
                },
            )?;
            self.words = words;
        } else {
            let mut t = 0.;
            for k in (0..=codes.len() - 2008).step_by(1650) {
                let words = scope_words(&codes[k..k + 2000], 1, self.memory.tip_div, name);
                if self.words.is_empty() {
                    SCOPE.advance(
                        &mut self.scope,
                        PanelDrive {
                            settings,
                            words: &words,
                            scan: Scan::Warm(12),
                        },
                    )?;
                    self.words = words.clone()
                }
                if trial {
                    break;
                }
                let now = (k + 2007) as f64 / RATE;
                SCOPE.advance(
                    &mut self.scope,
                    PanelDrive {
                        settings,
                        words: &self.words,
                        scan: Scan::Elapsed(now - t),
                    },
                )?;
                self.words = words;
                t = now;
            }
            if !trial {
                SCOPE.advance(
                    &mut self.scope,
                    PanelDrive {
                        settings,
                        words: &self.words,
                        scan: Scan::Elapsed(BLOCK as f64 / RATE - t),
                    },
                )?
            }
        }
        if power.is_empty() {
            return Ok(());
        }
        let adc = f.get("DP.ADC");
        let max = 2f64.powf(num(adc, "bits")) - 1.;
        let reference = num(adc, "refV");
        let stride = (RATE / num(adc, "rate")).round() as usize;
        for j in 0..3 {
            let scale = f.get("DP.MCU")["scales"][j].as_f64().unwrap();
            let mut sum = 0.;
            let mut count = 0;
            for i in (0..BLOCK).step_by(stride) {
                let v = bias[j + 5] + power[(j + 5) * BLOCK + i];
                sum += ((v / reference).clamp(0., 1.) * max).round();
                count += 1
            }
            let digits = if j == 2 { 1000. } else { 100. };
            self.meter[j] = (sum / count as f64 * reference / max * scale * digits).round() / digits
        }
        let logic = bias[8] + power[8 * BLOCK..9 * BLOCK].iter().sum::<f64>() / BLOCK as f64;
        let d = f.get("DP.bridge");
        let words = meter_words(self.meter, cc, num(d, "setV"), num(d, "limit"));
        SUPPLY.advance(
            &mut self.supply,
            PanelDrive {
                settings: panel(f.get("DP.TFT"), f.get("DP.BL"), logic),
                words: &words,
                scan: Scan::Warm(12),
            },
        )
    }
}
pub fn scan_current(charge: &[f64], t: f64) -> f64 {
    let phase = t * charge.len() as f64 * 60.;
    let line = phase.floor();
    let rc = 450e-9 * 0.6;
    charge[(line as isize).rem_euclid(charge.len() as isize) as usize]
        * 1e-12
        * (-(phase - line) / (charge.len() as f64 * 60. * rc)).exp()
        / rc
}
