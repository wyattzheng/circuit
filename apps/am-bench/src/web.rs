//! A single binary exchange per command. The UI instance owns replay state.
//! Only the serial worker instance allocates a nonlinear solve.
use crate::{
    capture::Capture,
    fixture::*,
    hardware::SCOPE,
    scope::{SPANS, ScopeMemory, scope_band},
    signals::{BLOCK, RATE},
};
use circuit_core::{ClockedElement, Result};
use circuit_elements::instruments::{
    PanelDrive, PanelSettings, PanelState, Scan, Spectrum, SpectrumView, scope_words,
    spectrum_words,
};
use serde_json::{Value, json};
use std::cell::RefCell;
#[derive(Default)]
struct App {
    dial: crate::tuning::Dial,
    bytes: Vec<u8>,
    session: Option<Capture>,
    startup_bench: Option<(Option<f64>, crate::oscillation::Bench)>,
    screen: Option<Replay>,
    tap: String,
    memory: ScopeMemory,
    fft: Option<SpectrumView>,
}
struct Replay {
    memory: ScopeMemory,
    spectrum: Option<Spectrum>,
    words: Vec<u16>,
    vdd: f64,
    state: PanelState,
    pos: usize,
}
impl Replay {
    fn tune(&mut self, fft: Option<SpectrumView>, tap: &str) -> Result<()> {
        if let Some(view) = fft {
            if self.spectrum.is_none() {
                self.spectrum = Some(self.memory.spectrum()?);
            }
            self.words = spectrum_words(self.spectrum.as_ref().unwrap(), view, tap);
        }
        Ok(())
    }
}
thread_local! {static APP:RefCell<App>=RefCell::new(App::default());}
#[unsafe(no_mangle)]
pub extern "C" fn dial(aim: f64, dir: i32) -> f64 {
    APP.with_borrow_mut(|a| {
        if dir == 2 {
            a.dial.grip(aim);
            aim
        } else {
            a.dial.adjust(aim, dir)
        }
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn reserve(len: usize) -> usize {
    APP.with_borrow_mut(|a| {
        a.bytes.resize(len, 0);
        a.bytes.as_mut_ptr() as usize
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn address() -> usize {
    APP.with_borrow(|a| a.bytes.as_ptr() as usize)
}
#[unsafe(no_mangle)]
pub extern "C" fn request(command: u32) -> i32 {
    APP.with_borrow_mut(|a| match a.call(command) {
        Ok(()) => a.bytes.len() as i32,
        Err(msg) => {
            a.bytes = msg.into_bytes();
            -(a.bytes.len() as i32)
        }
    })
}
impl App {
    fn call(&mut self, command: u32) -> Result<()> {
        match command {
            9 => {
                let (gap, p): (Option<f64>, [f64; 3]) =
                    serde_json::from_slice(&self.bytes).map_err(|e| e.to_string())?;
                if self
                    .startup_bench
                    .as_ref()
                    .is_none_or(|(prev, _)| *prev != gap)
                {
                    let bench = match gap {
                        Some(mm) => crate::oscillation::Bench::with_gap(mm)?,
                        None => crate::oscillation::Bench::new()?,
                    };
                    self.startup_bench = Some((gap, bench));
                }
                let data = self.startup_bench.as_ref().unwrap().1.measure(p, false)?;
                self.bytes = serde_json::to_vec(&data).map_err(|e| e.to_string())?;
            }
            0 | 1 | 8 => {
                let data: Value = serde_json::from_slice(&self.bytes).map_err(|e| e.to_string())?;
                let mut c = Configuration {
                    index: data["index"].as_u64().ok_or("unknown circuit")? as usize,
                    tap: data["tap"].as_u64().map(|x| x as usize),
                    cells: data["cells"] == true,
                    open: data["open"] == true,
                    tank: data["tank"] == true,
                    flip: data["flip"] == true,
                    wiring: None,
                    jumper_mm: data["jumperMm"].as_f64(),
                    changes: serde_json::from_value(data["changes"].clone())
                        .map_err(|e| e.to_string())?,
                };
                if let Some(mm) = data["leadSpacing"].as_f64() {
                    let mut wired = S9018Bench::for_index(c.index)?
                        .configuration(mm, c.tap.ok_or("missing tip")?)?;
                    let wiring = wired.wiring.as_mut().ok_or("missing bench wiring")?;
                    if let Some(x) = data["extension"].as_bool() {
                        wiring.extension = x;
                    }
                    if let Some(x) = data["collectorLead"].as_bool() {
                        wiring.collector_lead = x;
                    }
                    wired.changes.extend(c.changes);
                    c = wired;
                }
                if c.index > 5 {
                    return Err("invalid circuit".into());
                }
                if command == 1 {
                    let capture = Capture::new(&c)?;
                    self.bytes.clear();
                    if let Some(lead) = capture.receiver.fixture.view["geometry"].get("leadSpacing")
                    {
                        self.bytes = serde_json::to_vec(lead).map_err(|e| e.to_string())?;
                    }
                    self.session = Some(capture);
                    return Ok(());
                }
                let mut f = Fixture::load(&c)?;
                // A geometry preview leaves the current acquisition and LCD intact.
                if command == 8 {
                    let wire = f.view["parts"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|p| p["userData"]["key"] == "jumpHeight")
                        .ok_or("missing jumper")?;
                    self.bytes = serde_json::to_vec(&wire["args"][0]).map_err(|e| e.to_string())?;
                    return Ok(());
                }
                self.screen = None;
                self.memory = ScopeMemory::for_fixture(&f);
                self.tap = f.terminals["scope"]["labels"][f.tap]
                    .as_str()
                    .unwrap()
                    .to_string();
                let mut values = json!({});
                for part in &f.parts {
                    let id = text(part, "ref");
                    let p = &part["params"];
                    if part["type"] == "BenchDetector" {
                        for (key, _) in crate::detector::LOAD {
                            let (unit, scale) = if key.starts_with('C') {
                                ("pF", 1e-12)
                            } else {
                                ("Ω", 1.)
                            };
                            values[key] = json!({"unit":unit,"scale":scale,"value":(num(p,key)/scale*1e6).round()/1e6});
                        }
                        continue;
                    }
                    let (unit, scale, value) = match text(part, "type") {
                        "Resistor" | "LeadedResistor" => (
                            "Ω",
                            1.,
                            num(p, "ohm")
                                - part["contacts"]
                                    .as_array()
                                    .into_iter()
                                    .flatten()
                                    .map(|x| num(x, "ohm"))
                                    .sum::<f64>(),
                        ),
                        "Capacitor" | "VariableCapacitor" if num(p, "farad") >= 1e-9 => {
                            ("nF", 1e-9, num(p, "farad"))
                        }
                        "Capacitor" | "VariableCapacitor" => ("pF", 1e-12, num(p, "farad")),
                        "S9018" => ("hFE", 1., num(p, "hfe")),
                        _ => continue,
                    };
                    values[id] =
                        json!({"unit":unit,"scale":scale,"value":(value/scale*1e6).round()/1e6})
                }
                // Resistor rings and labels belong to the same revision as the terminals.
                for object in f.view["parts"].as_array_mut().unwrap() {
                    let key = object["userData"]["key"].as_str().unwrap_or("").to_owned();
                    let id = match key.as_str() {
                        "b1" => "Q1",
                        "b2" => "Q2",
                        "bx" => "QX",
                        "cf" => "CF",
                        _ => &key,
                    };
                    let Some(value) = values[id]["value"].as_f64() else {
                        continue;
                    };
                    let unit = values[id]["unit"].as_str().unwrap_or_default();
                    object["userData"]["title"] = json!(format!("{id} · {value} {unit}"));
                    if matches!(id, "C1" | "C2" | "C3" | "C4" | "C104" | "Cfb")
                        && f.terminals["detector"]["ref"] == "bench.detector"
                    {
                        if let Some(label) = object["children"]
                            .as_array_mut()
                            .and_then(|kids| kids.last_mut())
                        {
                            label["args"][3] = json!(match (unit, value) {
                                ("pF", 470.) => "471".into(),
                                ("pF", 100.) => "101".into(),
                                ("nF", 100.) => "104".into(),
                                ("nF", _) => format!("{value}n"),
                                _ => format!("{value}p"),
                            });
                        }
                    }
                    if unit == "Ω"
                        && value >= 10.
                        && value < 1e9
                        && object["children"].as_array().is_some_and(|x| x.len() == 7)
                    {
                        let colors = [
                            0x272727, 0x783f25, 0xdc3e35, 0xeb762b, 0xf4dc24, 0x21844d, 0x3771be,
                            0x953c97, 0x949895, 0xf5f5ef,
                        ];
                        let mut e = value.log10().floor() as usize - 1;
                        let mut digits = (value / 10f64.powi(e as i32)).round() as usize;
                        if digits == 100 {
                            digits = 10;
                            e += 1
                        }
                        for (k, n) in [digits / 10, digits % 10, e].into_iter().enumerate() {
                            object["children"][k + 3]["args"][3] = json!(colors[n])
                        }
                    }
                }
                self.bytes = serde_json::to_vec(
                    &json!({"geometry":f.view,"values":values,"tap":self.tap,"spans":SPANS}),
                )
                .map_err(|e| e.to_string())?;
            }
            2 => {
                let c = self.session.as_mut().ok_or("uninitialized circuit")?;
                c.displays.fft = self.fft;
                c.advance()?;
                self.bytes = c.packet()?
            }
            3 => {
                let c = self.session.as_ref().ok_or("uninitialized circuit")?;
                self.bytes = c
                    .receiver
                    .sound(32768)?
                    .into_iter()
                    .flat_map(f32::to_le_bytes)
                    .collect()
            }
            4 => {
                if self.bytes.len() != 88 + 2 * BLOCK + 160 * 80 * 4 {
                    return Err("incomplete ADC record".into());
                }
                let vdd = f64::from_le_bytes(self.bytes[24..32].try_into().unwrap());
                let codes: Vec<_> = self.bytes[88..88 + BLOCK * 2]
                    .chunks_exact(2)
                    .map(|v| i16::from_le_bytes([v[0], v[1]]))
                    .collect();
                let seq = f64::from_le_bytes(self.bytes[16..24].try_into().unwrap()) as usize;
                let (state, mut memory) = match self.screen.take() {
                    Some(old) if seq > 1 => (old.state, old.memory),
                    _ => (PanelState::new(SCOPE.surface)?, self.memory.clone()),
                };
                memory.push(seq, &codes);
                let mut replay = Replay {
                    vdd,
                    memory,
                    pos: 0,
                    state,
                    spectrum: None,
                    words: vec![],
                };
                replay.tune(self.fft, &self.tap)?;
                self.screen = Some(replay);
                let mut packet = self.bytes[..88].to_vec();
                packet.extend((BLOCK as f64).to_le_bytes());
                packet.extend(RATE.to_le_bytes());
                packet.extend_from_slice(&self.bytes[88 + BLOCK * 2..]);
                self.next()?;
                packet.extend_from_slice(&self.bytes);
                self.bytes = packet;
            }
            5 => self.next()?,
            6 => {
                let data: Value = serde_json::from_slice(&self.bytes).map_err(|e| e.to_string())?;
                let mode = data["mode"].as_str().ok_or("missing scope mode")?;
                let fft = scope_band(mode)?.map(|band| SpectrumView {
                    band,
                    cursor_x: data["cursor"].as_f64(),
                });
                if let Some(screen) = &mut self.screen {
                    screen.tune(fft, &self.tap)?;
                }
                self.fft = fft;
                self.bytes.clear();
            }
            7 => {
                let data = match (
                    self.fft,
                    self.screen.as_ref().and_then(|d| d.spectrum.as_ref()),
                ) {
                    (Some(view), Some(s)) => {
                        let band = view.band;
                        let marker = view.marker(s);
                        let peak = s.peak(band);
                        json!({"binHz":s.bin_hz, "samples":(s.dbv.len()-1)*2,
                            "startHz":band.start_hz,"endHz":band.end_hz,
                            "peakHz":peak.map(|p|p.0),"peakDbv":peak.map(|p|p.1),
                            "markerHz":marker.map(|p|p.0),"markerDbv":marker.map(|p|p.1),"clipped":s.clipped,"flat":s.flat})
                    }
                    _ => Value::Null,
                };
                self.bytes = data.to_string().into_bytes();
            }
            _ => return Err("invalid command".into()),
        }
        Ok(())
    }
    fn next(&mut self) -> Result<()> {
        let d = self.screen.as_mut().ok_or("no acquisition")?;
        if self.fft.is_none() {
            let codes = d.memory.latest();
            if d.pos + 2008 > codes.len() {
                d.pos = 0
            }
            d.words = scope_words(&codes[d.pos..d.pos + 2000], 1, d.memory.tip_div, &self.tap);
            d.pos += 1650;
        }
        let scan = if d.state.frames == 0 {
            Scan::Warm(12)
        } else {
            Scan::Frame
        };
        let settings = PanelSettings {
            vdd: d.vdd,
            lamp_v: d.vdd,
            ..Default::default()
        };
        SCOPE.advance(
            &mut d.state,
            PanelDrive {
                words: &d.words,
                settings,
                scan,
            },
        )?;
        self.bytes.clone_from(&d.state.rgba);
        Ok(())
    }
}

thread_local! {
    static FRAMING:RefCell<[f64;6]>=const{RefCell::new([0.;6])};
}
#[unsafe(no_mangle)]
pub extern "C" fn overview(aspect: f64, supply_x: f64, scope_x: f64, clip_z: f64) -> *const f64 {
    let f = crate::framing::overview(aspect, supply_x, scope_x, clip_z);
    FRAMING.with_borrow_mut(|a| {
        *a = [
            f.eye.0, f.eye.1, f.eye.2, f.target.0, f.target.1, f.target.2,
        ];
        a.as_ptr()
    })
}
