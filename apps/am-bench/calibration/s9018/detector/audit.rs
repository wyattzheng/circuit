//! Measured RF and AF are separate acquisitions. The supply experiment has its
//! own simultaneous simulated observations. No measured ADC data enter the solve.
use super::replay;
use circuit_core::Result;
use circuit_elements::instruments::Transform;
use std::{f64::consts::TAU, path::Path};

const PWM: f64 = 249_927.3;
const N: usize = 524288;
type Pair = [f64; 2];

fn frame(path: &Path) -> Result<(f64, Vec<f64>)> {
    let raw = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut pieces = raw.splitn(3, |&v| v == b'\n');
    pieces.next();
    let fields: Vec<_> = std::str::from_utf8(pieces.next().ok_or("missing header")?)
        .map_err(|e| e.to_string())?
        .split(',')
        .collect();
    let codes = pieces.next().ok_or("missing ADC samples")?;
    let num = |i: usize| -> Result<f64> {
        fields
            .get(i)
            .ok_or("missing field")?
            .parse::<f64>()
            .map_err(|e| e.to_string())
    };
    let (fs, step, zero) = (1. / num(5)?, num(8)?, num(10)?);
    if fields[0] != "CHAN1"
        || codes.len() != 520192
        || num(3)? != codes.len() as f64
        || !matches!(fs, 100_000.0..=50_000_000.0)
        || step != 0.0073125
        || zero != 128.
        || codes.iter().any(|&b| b == 255 || b == 0)
    {
        return Err("unexpected scale, sample count, or clipped ADC frame".into());
    }
    Ok((
        fs,
        codes.iter().map(|&b| (b as f64 - zero) * step).collect(),
    ))
}

// Band integrals are in mV RMS.
fn audio(fft: &Transform, x: &[f64], fs: f64) -> Pair {
    levels(fft, x, fs, [(1400., 1650.), (2800., 3300.)])
}

// Hann bin powers in volts squared. Zero padding does not increase
// the physical frequency resolution of an acquisition.
fn power(fft: &Transform, x: &[f64]) -> Vec<f64> {
    let mean = x.iter().sum::<f64>() / x.len() as f64;
    let mut re = vec![0.; N];
    for (i, &v) in x.iter().enumerate() {
        re[i] = (v - mean) * (1. - (TAU * i as f64 / x.len() as f64).cos());
    }
    let (mut a, mut b) = (vec![0.; N], vec![0.; N]);
    fft.apply(&re, &vec![0.; N], &mut a, &mut b, 1);
    let norm = 2. / (1.5 * x.len() as f64 * N as f64);
    a.iter()
        .zip(b)
        .take(N / 2)
        .map(|(a, b)| norm * (a * a + b * b))
        .collect()
}

fn levels<const B: usize>(fft: &Transform, x: &[f64], fs: f64, bands: [(f64, f64); B]) -> [f64; B] {
    let p = power(fft, x);
    bands.map(|(lo, hi)| {
        let first = (lo * N as f64 / fs).ceil() as usize;
        let last = (hi * N as f64 / fs).floor() as usize;
        1000. * p[first..=last].iter().sum::<f64>().sqrt()
    })
}

fn filtered(
    fft: &Transform,
    x: &[f64],
    fs: f64,
    keep: impl Fn(f64) -> bool,
    analytic: bool,
) -> (Vec<f64>, Vec<f64>) {
    let mut input = x.to_vec();
    input.resize(N, 0.);
    let (mut a, mut b) = (vec![0.; N], vec![0.; N]);
    fft.apply(&input, &vec![0.; N], &mut a, &mut b, 1);
    for j in 0..N {
        let f = j.min(N - j) as f64 * fs / N as f64;
        if !keep(f) || (analytic && j >= N / 2) {
            a[j] = 0.;
            b[j] = 0.;
        }
        b[j] = -b[j];
    }
    let mut im = vec![0.; N];
    fft.apply(&a, &b, &mut input, &mut im, 1);
    let scale = if analytic { 2. } else { 1. } / N as f64;
    input.truncate(x.len());
    im.truncate(x.len());
    input.iter_mut().for_each(|v| *v *= scale);
    im.iter_mut().for_each(|v| *v *= -scale);
    (input, im)
}

// Use a disjoint high-frequency band as the timing reference, so selecting
// bursts cannot select for stronger in-band RF by construction.
fn burst_contrast(fft: &Transform, x: &[f64], fs: f64) -> Result<f64> {
    let analytic =
        |v: &[f64], lo: f64, hi: f64| filtered(fft, v, fs, |f| (lo..hi).contains(&f), true);
    let (a, b) = analytic(x, 1.7e6, 2.8e6);
    let env: Vec<_> = a.iter().zip(b).map(|(re, im)| re.hypot(im)).collect();
    let (a, b) = analytic(&env, 1300., 1700.);
    let phase: Vec<_> = a
        .iter()
        .zip(b)
        .map(|(re, im)| im.atan2(*re).abs())
        .collect();
    let excess = [810e3, 610e3, 1010e3].map(|center| {
        let (re, im) = analytic(x, center - 50e3, center + 50e3);
        let mut sums = [0.; 2];
        let mut count = [0usize; 2];
        for (i, &p) in phase.iter().enumerate() {
            let k = if p < 0.8 {
                0
            } else if p > 1.75 {
                1
            } else {
                continue;
            };
            sums[k] += re[i] * re[i] + im[i] * im[i];
            count[k] += 1;
        }
        0.5 * (sums[0] / count[0] as f64 - sums[1] / count[1] as f64)
    });
    if excess.iter().any(|p| !p.is_finite() || *p <= 0.) {
        return Err("insufficient burst contrast".into());
    }
    Ok(10. * (2. * excess[0] / (excess[1] + excess[2])).log10())
}

// If the second line is a harmonic of the pulse train, phase(2f)-2*phase(f)
// stays close to a constant even when individual periods vary.
fn harmonic_lock(fft: &Transform, af: &[f64], fs: f64) -> f64 {
    let (u, v) = filtered(fft, af, fs, |f| (1180.0..1830.).contains(&f), true);
    let (a, b) = filtered(fft, af, fs, |f| (2650.0..3360.).contains(&f), true);
    let edge = (0.002 * fs).round() as usize;
    let (mut sn, mut cs) = (0., 0.);
    for i in edge..af.len() - edge {
        let (s, c) = (2. * v[i].atan2(u[i]) - b[i].atan2(a[i])).sin_cos();
        sn += s;
        cs += c;
    }
    sn.hypot(cs) / (af.len() - 2 * edge) as f64
}

pub(super) fn run(folder: &Path) -> Result<()> {
    let fft = Transform::new(N);
    let (af_rate, af) = frame(&folder.join("tuneAf-001.frame"))?;
    let measured = audio(&fft, &af, af_rate);
    println!(
        "AF harmonic phase locking {:.3}",
        harmonic_lock(&fft, &af, af_rate)
    );
    println!("AF measured independently, mV RMS {measured:.3?}");
    let mut rows = vec![];
    for i in 0..6 {
        let path = folder.join(format!("simRF-{i:03}.frame"));
        let (fs, mut x) = frame(&path)?;
        if fs != 6250000. {
            return Err("unexpected RF sampling rate".into());
        }
        let mean = x.iter().sum::<f64>() / x.len() as f64;
        x.iter_mut().for_each(|v| *v -= mean);
        let measure = |v: &[f64], linear| -> Result<Pair> {
            let y = replay(fs, v, linear)?;
            let skip = (fs * 1e-3).round() as usize;
            Ok(audio(&fft, &y[skip..y.len() - skip], fs))
        };
        let comb = |f: f64| f > PWM * 0.5 && (f - PWM * (f / PWM).round()).abs() <= 6000.;
        let mw = |f: f64| (700e3..900e3).contains(&f);
        // A diagnostic ideal passband applied after acquisition. This is not
        // the RF response of the actual LC tank or a receiver setting.
        let narrow_line = |f: f64| (f - 809885.).abs() < 200.;
        let channel = |f: f64| (f - 810000.).abs() < 4500.;
        let masked =
            |keep: &dyn Fn(f64) -> bool| measure(&filtered(&fft, &x, fs, keep, false).0, false);
        let row = [
            measure(&x, false)?,
            masked(&|f| !comb(f))?,
            masked(&comb)?,
            masked(&|f| !mw(f))?,
            masked(&mw)?,
            measure(&x, true)?,
            masked(&narrow_line)?,
            masked(&|f| !narrow_line(f))?,
            masked(&channel)?,
            masked(&|f| !channel(f))?,
            masked(&|f| f < 20e3)?,
            masked(&|f| f >= 20e3)?,
            masked(&|f| (760e3..860e3).contains(&f))?,
        ];
        println!(
            "simRF-{i:03} {row:.3?} excess {:.2} dB",
            burst_contrast(&fft, &x, fs)?
        );
        rows.push(row);
    }
    let median = |k: usize| {
        [0, 1].map(|i| {
            let mut v: Vec<_> = rows.iter().map(|r| r[k][i]).collect();
            v.sort_by(f64::total_cmp);
            (v[v.len() / 2] + v[(v.len() - 1) / 2]) * 0.5
        })
    };
    for (k, name) in [
        "all",
        "remove PWM bands",
        "only PWM bands",
        "remove 700–900 kHz",
        "only 700–900 kHz",
        "linear diode",
        "only 809.885 kHz ±200 Hz",
        "remove 809.885 kHz ±200 Hz",
        "only 810 kHz ±4.5 kHz",
        "remove 810 kHz ±4.5 kHz",
        "only below 20 kHz",
        "remove below 20 kHz",
        "only 760–860 kHz",
    ]
    .iter()
    .enumerate()
    {
        println!("{name} median mV RMS {:.3?}", median(k));
    }
    // Regression bounds distinguish the conversion mechanism. Do not tune
    // the simulation to force agreement with the separate AF measurement.
    for i in 0..2 {
        let full = median(0)[i];
        if !(full > 0.
            && measured[i] > 0.
            && (median(1)[i] / full - 1.).abs() < 0.05
            && median(2)[i] < 0.03 * full
            && median(3)[i] < 0.07 * full
            && (median(4)[i] / full - 1.).abs() < 0.06
            && median(5)[i] < 0.01 * full)
        {
            return Err("detector spectral controls changed".into());
        }
    }
    Ok(())
}

/// Individual acquisitions at different probe positions must stay separate.
/// Only the 760–860 kHz analytic magnitude is compared, never the RF phase.
pub(super) fn stages(paths: impl Iterator<Item = String>) -> Result<()> {
    let fft = Transform::new(N);
    println!(
        "file,fs_Hz,rf_mV_rms,raw1_mV,raw2_mV,env1_mV,env2_mV,harmonic_lock,env_1130_mV,env_2270_mV"
    );
    for file in paths {
        let path = Path::new(&file);
        let (fs, mut x) = frame(path)?;
        if ![6250000., 12500000., 25000000., 50000000.].contains(&fs) {
            return Err("unexpected RF rate".into());
        }
        let mean = x.iter().sum::<f64>() / x.len() as f64;
        x.iter_mut().for_each(|v| *v -= mean);
        let (re, im) = filtered(&fft, &x, fs, |f| (760e3..860e3).contains(&f), true);
        let env: Vec<_> = re.iter().zip(im).map(|(v, w)| v.hypot(w)).collect();
        let skip = (fs * 0.0005).round() as usize;
        let span = skip..x.len() - skip;
        let rms = 1000.
            * (re[span.clone()].iter().map(|v| v * v).sum::<f64>() / span.len() as f64).sqrt();
        let [r1, r2] = audio(&fft, &x[span.clone()], fs);
        let [v1, v2, u1, u2] = levels(
            &fft,
            &env[span],
            fs,
            [
                (1400., 1650.),
                (2800., 3300.),
                (1020., 1270.),
                (2030., 2530.),
            ],
        );
        let lock = harmonic_lock(&fft, &env, fs);
        let name = path
            .file_name()
            .ok_or("missing frame filename")?
            .to_string_lossy();
        println!(
            "{name},{fs:.0},{rms:.5},{r1:.5},{r2:.5},{v1:.5},{v2:.5},{lock:.5},{u1:.5},{u2:.5}"
        );
    }
    Ok(())
}

/// Inspect the measured RF independently of the nonlinear detector. Removing
/// the centre line alone can leave modulated sidebands. Also exclude the two
/// channel-width neighbourhoods, and analyse disjoint subbands separately.
pub(super) fn carrier(files: impl Iterator<Item = String>) -> Result<()> {
    let fft = Transform::new(N);
    println!("frame,peak_Hz,band,first_mV,second_mV");
    for file in files {
        let path = Path::new(&file);
        let name = path
            .file_name()
            .ok_or("missing filename")?
            .to_string_lossy();
        let (fs, mut x) = frame(path)?;
        if fs != 6.25e6 {
            return Err("expected 6.25 MS/s Q2.C capture".into());
        }
        let mean = x.iter().sum::<f64>() / x.len() as f64;
        x.iter_mut().for_each(|v| *v -= mean);
        let mw = |f: f64| (760e3..860e3).contains(&f);
        let p = power(&fft, &x);
        let hz = fs / N as f64;
        let peak = (0..p.len())
            .filter(|i| mw(*i as f64 * hz))
            .max_by(|i, j| p[*i].total_cmp(&p[*j]))
            .ok_or("no RF band")? as f64
            * hz;
        let skip = (fs * 0.0005).round() as usize;
        let show = |tag: &str, v: &[f64]| {
            let [first, second] = audio(&fft, &v[skip..v.len() - skip], fs);
            println!("{name},{peak:.2},{tag},{first:.6},{second:.6}");
        };
        show("raw", &x);
        let measure = |tag: &str, keep: &dyn Fn(f64) -> bool| {
            let (re, im) = filtered(&fft, &x, fs, |f| mw(f) && keep(f), true);
            let env: Vec<_> = re.iter().zip(im).map(|(a, b)| a.hypot(b)).collect();
            show(tag, &env);
        };
        let away = |f: f64, w: f64| (f - 801600.).abs() > w && (f - 809885.).abs() > w;
        measure("envelope", &|_| true);
        measure("remove_809885", &|f| (f - 809885.).abs() >= 200.);
        measure("remove_two_lines", &|f| away(f, 200.));
        measure("remove_two_channels", &|f| away(f, 4500.));
        measure("only_760_800k", &|f| f < 800e3);
        measure("only_820_860k", &|f| f >= 820e3);
    }
    Ok(())
}

/// Same envelope and voltage metrics as the physical stages, plus two lower
/// bands to track the repetition rate when the hysteresis window changes.
pub(super) fn bursts(bytes: &[u8]) -> Result<()> {
    use super::channels::{FIR_SPAN, MS, PROBES, RATE};
    let n = (MS * RATE / 1000.) as usize - FIR_SPAN;
    if bytes.len() != n * 8 * PROBES.len() {
        return Err("expected one complete supply_bursts capture".into());
    }
    let fft = Transform::new(N);
    let skip = (RATE * 0.0005) as usize;
    let show = |node: &str, kind: &str, x: &[f64]| {
        let v = levels(
            &fft,
            &x[skip..n - skip],
            RATE,
            [
                (1400., 1650.),
                (2800., 3300.),
                (900., 1200.),
                (1900., 2300.),
                (1020., 1270.),
                (2030., 2530.),
            ],
        );
        print!("{node},{kind}");
        for mv in v {
            print!(",{:.8e}", 1000. * mv);
        }
        println!();
    };
    println!(
        "node,kind,uV_1400_1650,uV_2800_3300,uV_900_1200,uV_1900_2300,uV_1020_1270,uV_2030_2530"
    );
    for ((a, b), buf) in PROBES.into_iter().zip(bytes.chunks_exact(n * 8)) {
        let name = format!("{a}-{b}");
        let x: Vec<_> = buf
            .chunks_exact(8)
            .map(|z| f64::from_le_bytes(z.try_into().unwrap()))
            .collect();
        if !x.iter().all(|v| v.is_finite()) {
            return Err("nonfinite voltage".into());
        }
        show(&name, "raw", &x);
        let (re, im) = filtered(&fft, &x, RATE, |f| (760e3..860e3).contains(&f), true);
        let env: Vec<_> = re.iter().zip(im).map(|(a, b)| a.hypot(b)).collect();
        show(&name, "envelope", &env);
        if (a, b) == ("c2", "G52") {
            // Diagnostic replay only. Drive exactly the voltage across the
            // detector input and local return, with the probe still at Q2.
            let diagnostic = |kind, v: &[f64], linear| -> Result<()> {
                show(
                    "replay",
                    kind,
                    &super::replay_with_load(RATE, v, linear, false)?,
                );
                Ok(())
            };
            diagnostic("full", &x, false)?;
            diagnostic("linear", &x, true)?;
            diagnostic("only_760_860k", &re, false)?;
            let lf = filtered(&fft, &x, RATE, |f| f < 20e3, false).0;
            diagnostic("only_below_20k", &lf, false)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncated_simulation_is_rejected() {
        assert!(bursts(&[0; 16]).is_err());
    }

    #[test]
    fn stage_envelope_and_raw_voltage_have_different_spectra() {
        let fft = Transform::new(N);
        let fs = 12.5e6;
        // One RF tone with AM at two exact FFT bins, no audio at the terminals.
        let x: Vec<_> = (0..N)
            .map(|i| {
                let phase = TAU * i as f64 / N as f64;
                (0.04 + 0.012 * (63. * phase).cos() + 0.004 * (126. * phase).cos())
                    * (33974. * phase).cos()
            })
            .collect();
        let (a, b) = filtered(&fft, &x, fs, |f| (760e3..860e3).contains(&f), true);
        let env: Vec<_> = a.iter().zip(b).map(|(v, w)| v.hypot(w)).collect();
        assert!(audio(&fft, &x, fs).iter().all(|v| *v < 1e-6));
        for (level, peak) in audio(&fft, &env, fs).into_iter().zip([12., 4.]) {
            assert!((level - peak / std::f64::consts::SQRT_2).abs() < 1e-5);
        }
    }
}
