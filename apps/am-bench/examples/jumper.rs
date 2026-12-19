//! Sweep installed jumper positions. Each row uses a new, automatically
//! tuned circuit and the same first 4 ms of the station and noise sources.
use am_bench::{
    capture::Capture,
    fixture::Configuration,
    receiver::{CARRIER, Receiver, dot, row},
};
use circuit_core::Result;

fn response(r: &Receiver) -> Result<(f64, f64, f64)> {
    let s = &r.solver;
    let out = row(s, "b3", "guard");
    let input = &s.equations().drives["TX.990"];
    let gain = |hz| -> Result<f64> {
        let v = s.harmonic(hz, input, false)?;
        let (a, b) = v.split_at(input.len());
        Ok(dot(a, &out).hypot(dot(b, &out)))
    };
    // Locate this passband's peak before seeking both half-power points.
    let (mut lo, mut hi) = (CARRIER - 10000., CARRIER + 10000.);
    for _ in 0..24 {
        let third = (hi - lo) / 3.;
        if gain(lo + third)? > gain(hi - third)? {
            hi -= third;
        } else {
            lo += third;
        }
    }
    let peak = (lo + hi) / 2.;
    let limit = gain(peak)? / 2f64.sqrt();
    let edge = |side: f64| -> Result<f64> {
        let (mut near, mut far) = (0., 10000.);
        if gain(peak + far * side)? > limit {
            return Err("half-power point outside search interval".into());
        }
        for _ in 0..18 {
            let mid = (near + far) / 2.;
            if gain(peak + mid * side)? > limit {
                near = mid;
            } else {
                far = mid;
            }
        }
        Ok((near + far) / 2.)
    };
    Ok((gain(CARRIER)?, peak, edge(-1.)? + edge(1.)?))
}

fn main() -> Result<()> {
    println!(
        "receiver,midpoint_mm,cv_pF,ac_gain_990,peak_Hz,bw3dB_Hz,adc_bin_Hz,adc_990_mVrms,adc_999_mVrms,adc_1000_mVrms,clipped"
    );
    for arg in std::env::args().skip(1) {
        let jumper_mm = match arg.as_str() {
            "default" => None,
            _ => Some(arg.parse().map_err(|_| format!("invalid distance {arg}"))?),
        };
        for (index, name) in ["direct", "regen"].iter().enumerate() {
            let mut c = Capture::new(&Configuration {
                index,
                tap: Some(3),
                jumper_mm,
                ..Default::default()
            })?;
            let mm = c.receiver.fixture.view["geometry"]["jumper"]["mm"]
                .as_f64()
                .unwrap();
            let cv = c.receiver.cv;
            let (gain, peak, bw) = response(&c.receiver)?;
            eprintln!("{name} {mm:.2} mm, gain {gain:.1}, BW {bw:.1} Hz");
            for _ in 0..16 {
                c.advance()?;
            }
            let s = c.displays.memory.spectrum()?;
            let mv = |hz: f64| 1e3 * 10f64.powf(s.dbv[(hz / s.bin_hz).round() as usize] / 20.);
            println!(
                "{name},{mm:.5},{cv:.2},{gain:.2},{peak:.1},{bw:.1},{},{:.5},{:.5},{:.5},{}",
                s.bin_hz,
                mv(CARRIER),
                mv(999000.),
                mv(1000000.),
                s.clipped
            );
        }
    }
    Ok(())
}
