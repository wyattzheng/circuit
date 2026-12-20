//! Small-signal sensitivity to separate test perturbations. Relative shape
//! for equal input PSD in each band, no claims about the actual source PSD.
use am_bench::{
    detector::loaded_pair,
    receiver::{dot, row},
};
use circuit_core::Result;
fn main() -> Result<()> {
    let r = loaded_pair(249927.3, 810000.)?;
    let s = &r.solver;
    let probe = row(s, "c2", "guard");
    // The Station stamp is a pair of winding EMFs. Use its drive vector
    // only, without using the example station's frequency or programme.
    let inputs = [
        s.equations().drives["TX.990"].clone(),
        row(s, "DP.bridge", "0"),
        row(s, "P39", "G35"),
        row(s, "vac", "G35"),
        row(s, "b1", "e1"),
    ];
    // Equal winding EMF at each frequency. Include the secondary, biased
    // transistors, probe and detector when reporting loaded selectivity.
    let primary = row(s, "van", "vac");
    let rod_response = |hz: f64| -> Result<[f64; 2]> {
        let v = s.harmonic(hz, &inputs[0], false)?;
        let (a, b) = v.split_at(probe.len());
        Ok([&primary, &probe].map(|out| dot(out, a).hypot(dot(out, b))))
    };
    let reference = rod_response(810000.)?;
    for offset in [
        -40000, -20000, -9000, -4500, -3000, -1500, 0, 1500, 3000, 4500, 9000, 20000, 40000,
    ] {
        let hz = 810000 + offset;
        let [lc, q2] = rod_response(hz as f64)?;
        eprintln!(
            "{hz} Hz relative to centre, tuned LC {:.2}% Q2.C {:.2}%",
            100. * lc / reference[0],
            100. * q2 / reference[1]
        );
    }
    // Same small perturbation at each entry port, in isolation. Refer the
    // current-driven tests to the local voltage actually developed at the
    // port. Compare AC voltage transfer only, without rectification.
    let secondary = row(s, "couple1", "sg");
    let first = row(s, "c1", "e1");
    let second = row(s, "b2", "e2");
    for (name, drive, terminal) in [
        ("winding EMF", &inputs[0], false),
        ("C1 input", &secondary, true),
        ("Q1.C", &first, true),
        ("Q2.B", &second, true),
        ("rail", &inputs[2], true),
    ] {
        let gain = |hz: f64| -> Result<f64> {
            let v = s.harmonic(hz, drive, false)?;
            let (a, b) = v.split_at(probe.len());
            let mag = |v: &[f64]| dot(v, a).hypot(dot(v, b));
            Ok(mag(&probe) / if terminal { mag(drive) } else { 1. })
        };
        let center = gain(810000.)?;
        for hz in [1500., 3000., 807000., 808500., 810000., 811500., 813000.] {
            let g = gain(hz)?;
            eprintln!(
                "{name} -> Q2.C at {hz} Hz: {g:.6e} V/V, {:.2} dB relative to 810 kHz",
                20. * (g / center).log10()
            );
        }
    }
    let mut sums = [[0.; 5]; 3];
    println!("Hz,rod_V_per_V,bridge_V_per_V,rail_V_per_V,return_V_per_V,base_V_per_A");
    for hz in (300000..=1300000).step_by(5000) {
        print!("{hz}");
        for (i, source) in inputs.iter().enumerate() {
            let v = s.harmonic(hz as f64, source, false)?;
            let (a, b) = v.split_at(probe.len());
            let mag = |out: &[f64]| dot(out, a).hypot(dot(out, b));
            // Divide a test current response by the voltage it induces at
            // the same terminal pair, to refer it to measured ripple volts.
            let scale = if i == 2 || i == 3 { mag(source) } else { 1. };
            let gain = mag(&probe) / scale;
            print!(",{gain:.7e}");
            for (sum, center) in sums.iter_mut().zip([810000, 610000, 1010000]) {
                if (center - 50000..center + 50000).contains(&hz) {
                    sum[i] += gain * gain;
                }
            }
        }
        println!();
    }
    for (i, name) in ["rod", "bridge", "rail", "return", "base"]
        .iter()
        .enumerate()
    {
        let db = 10. * (2. * sums[0][i] / (sums[1][i] + sums[2][i])).log10();
        eprintln!("{name} contrast {db:.2} dB");
    }
    Ok(())
}
