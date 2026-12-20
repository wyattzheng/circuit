use crate::fixture::*;
use circuit_core::{Circuit, Element, Point, Result};
use circuit_elements::{
    instruments::{LogicRail, SenseAmp},
    radio::*,
    *,
};
use serde_json::Value;
use std::rc::Rc;
fn component(part: &Value, count: usize, cj: Option<f64>) -> Result<Rc<dyn Element>> {
    let p = &part["params"];
    let n = |k| num(p, k);
    let ohm = n("ohm");
    let gain = n("gain");
    let kind = text(part, "type");
    let len = part["pins"].as_array().unwrap().len();
    let drive = |scale: f64, bias: f64| {
        let mut weights = vec![0.; len];
        weights[0] = -scale;
        if len > 1 {
            weights[1] = scale
        }
        Rc::new(Drive {
            weights,
            bias,
            branch: len == 1,
        })
    };
    Ok(match kind {
        "IFTransformer" => {
            let mut t = IfTransformer::stage(text(part, "ref")[2..].parse().unwrap(), count, 76.)?;
            t.henry = n("henry");
            t.farad = n("farad");
            t.q = n("q");
            t.k = n("k");
            t.primary_k = n("primaryK");
            t.stray = n("stray");
            t.secondary_c = n("secondaryC");
            t.turns = std::array::from_fn(|k| p["turns"][k].as_u64().unwrap() as u32);
            Rc::new(t.circuit()?.into_element(IF_PORTS)?)
        }
        "Rail" | "RFLead" | "Wire" | "Inductor" | "LeadedResistor" => Rc::new(Lead {
            coil: Inductor(n("henry")),
            ohm,
            volt: n("volt"),
            losses: p["terms"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|r| (r[0].as_f64().unwrap(), r[1].as_f64().unwrap()))
                .collect(),
        }),
        "Flyback" => Rc::new(circuit_elements::instruments::Flyback {
            switch: Lead {
                coil: Inductor(0.),
                ohm: n("switch_ohm"),
                volt: 0.,
                losses: vec![],
            },
            rectified_v: n("rectified_v"),
            output_v: n("output_v"),
            turns_ratio: n("turns_ratio"),
            magnetizing_h: n("magnetizing_h"),
            peak_a: n("peak_a"),
            efficiency: n("efficiency"),
            reservoir_f: n("reservoir_f"),
            window_v: n("window_v"),
            clock_hz: n("clock_hz"),
            spread: n("spread"),
            edge_s: n("edge_s"),
        }),
        "SynchronousBridge" => Rc::new(circuit_elements::instruments::Bridge {
            package: Lead {
                coil: Inductor(n("henry")),
                ohm,
                volt: n("volt"),
                losses: vec![],
            },
            frequency: n("frequency"),
            edge: n("edge_ns") * 1e-9,
            set_v: n("setV"),
            limit: n("limit"),
            hysteresis: n("hysteresis_v"),
        }),
        "Resistor" => Rc::new(Resistor(ohm)),
        "Capacitor" | "VariableCapacitor" => Rc::new(Capacitor(n("farad"))),
        "ParasiticCapacitor" | "SwitchPatch" => Rc::new(ParasiticCapacitor {
            capacitor: Capacitor(n("farad")),
            origin: "device",
        }),
        "S9018" => Rc::new(S9018 {
            hfe: n("hfe"),
            celsius: n("temp_C"),
        }),
        "BenchDetector" => Rc::new(
            crate::detector::with_load(false, crate::detector::LOAD.map(|(id, _)| n(id)))?
                .into_element(crate::detector::PINS)?,
        ),
        "TwoAP10" => Rc::new(TwoAp10 {
            saturation: n("saturation_A"),
            junction_f: cj.ok_or("missing diode junction")?,
            thermal: n("thermal_V"),
        }),
        "LogicRail" => Rc::new(LogicRail {
            ohm,
            volt: n("volt"),
            gain: n("lineGain"),
        }),
        "SenseAmp" => Rc::new(SenseAmp { ohm, gain }),
        "Headphones" => Rc::new(Headphones {
            ohm,
            henry: n("inductance"),
            bl: n("gap_t") * n("active_m"),
            area: n("area"),
            mass: n("mass"),
            stiffness: n("stiffness"),
            volume: n("volume"),
            damping: n("damping"),
            leak: n("leak"),
        }),
        "AudioStage" => Rc::new(AudioStage {
            gain,
            pole_hz: n("pole_hz"),
            output_ohm: n("output_ohm"),
            noise_v: n("noise_v"),
            rail_share: n("rail_share"),
        }),
        "Oscillator" => Rc::new(VoltageSource(n("volt"))),
        "Station" | "SkyNoise" => Rc::new(Drive {
            weights: p["weights"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_f64().unwrap())
                .collect(),
            branch: true,
            bias: 0.,
        }),
        "Mixer" => Rc::new(Drive {
            weights: vec![0., -n("scale"), 0., 0., n("scale")],
            branch: false,
            bias: 0.,
        }),
        "CurrentSource" => drive(1., n("ampere")),
        "DrivePort" | "Spectrum" => drive(n("scale"), 0.),
        "Backlight" => drive(1., n("current_a")),
        "RowDriver" | "ADC" | "InputBuffer" => drive(1., 0.),
        "Geometry" | "Dipole" | "Table" | "ContactSocket" | "LoopMatrix" | "MeterADC"
        | "MeterFirmware" | "TFTArray" | "SampleClock" | "Reference" | "TrackHold"
        | "BitComparator" | "BipolarDAC" | "ResidueAmplifier" | "StageRegister" | "EdgeTrigger"
        | "CaptureRAM" | "Rasterizer" => Rc::new(TerminalGroup(len)),
        _ => return Err(format!("unknown component {kind}")),
    })
}
impl Fixture {
    pub fn circuit(&self, fields: &crate::fields::Fields) -> Result<Circuit> {
        let mut c = Circuit::new();
        let count = self.terminals["stages"].as_array().unwrap().len();
        let cj = self
            .parts
            .iter()
            .find(|p| p["ref"] == "D1.Cj")
            .map(|p| num(&p["params"], "farad"));
        for part in &self.parts {
            let pins = pins(part);
            let refs: Vec<_> = pins.iter().map(String::as_str).collect();
            let id = text(part, "ref");
            c.mount(id, component(part, count, cj)?, &refs, Point::ZERO)?;
            if part["type"] == "InputBuffer" {
                c.add(
                    "buffer.cap",
                    Capacitor(num(&part["params"], "input_pf") * 1e-12),
                    [refs[0], refs[1]],
                )?
            }
        }
        fields.register(&mut c)?;
        Ok(c)
    }
}
