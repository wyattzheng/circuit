//! RGB565 framebuffer produced from the instrument's capture RAM.
use super::{Band, Spectrum};

const ROM: &[u8] = include_bytes!("glyphs.bin");
fn text(p: &mut [u16], width: usize, mut x: usize, y: usize, s: &str, color: u16, z: usize) {
    for c in s.bytes().filter(|c| *c >= 32 && *c < 128) {
        let id = (c as usize - 32) * 8;
        for j in 0..14 * z {
            for i in 0..8 * z {
                let pos = (y + j) * width + x + i;
                if pos < p.len() && x + i < width && ROM[j / z * 768 + id + i / z] > 85 {
                    p[pos] = color
                }
            }
        }
        x += 8 * z
    }
}
pub fn scope_words(codes: &[i16], us: usize, div: f64, name: &str) -> Vec<u16> {
    let mut p = vec![0x08c4; 320 * 240];
    for y in 24..=216 {
        for x in 0..320 {
            if y % 24 == 0 || x % 32 == 0 {
                p[y * 320 + x] = if y == 120 { 0x342d } else { 0x21e8 }
            }
        }
    }
    let mut last = None;
    for x in 0..320 {
        let start = x * codes.len() / 320;
        let end = ((x + 1) * codes.len() / 320).max(start + 1);
        let mut a = 240;
        let mut b = 0;
        for &code in &codes[start..end] {
            let y = (120.5 - code as f64 * 0.75).floor() as i32;
            a = a.min(y);
            b = b.max(y)
        }
        if let Some(y) = last {
            a = a.min(y + 1);
            b = b.max(y - 1)
        }
        for y in a.max(24)..=b.min(216) {
            p[y as usize * 320 + x] = 0xfeab
        }
        last = Some((120.5 - codes[end - 1] as f64 * 0.75).floor() as i32);
    }
    let n = codes.len() as f64;
    let avg = codes.iter().map(|x| *x as f64).sum::<f64>() / n;
    let rms = (codes.iter().map(|x| (*x as f64 - avg).powi(2)).sum::<f64>() / n).sqrt() * div / 32.;
    let mark = if codes.iter().any(|&x| x == 127 || x == -128) {
        "CLIP"
    } else {
        "ADC"
    };
    text(
        &mut p,
        320,
        6,
        4,
        &format!("CH1 {name}  {us}us/div  10X  {mark}"),
        0x97fb,
        1,
    );
    text(
        &mut p,
        320,
        6,
        221,
        &format!("{}/div   {} RMS", voltage(div), voltage(rms)),
        0xff32,
        1,
    );
    p
}
pub fn meter_words([vin, v, i]: [f64; 3], cc: bool, set: f64, limit: f64) -> Vec<u16> {
    let mut p = vec![0x0022; 160 * 80];
    text(&mut p, 160, 4, 1, &format!("IN {vin:.2}V"), 0x76ff, 1);
    text(
        &mut p,
        160,
        125,
        1,
        if cc { "CC" } else { "CV" },
        if cc { 0xfa06 } else { 0x67fa },
        1,
    );
    text(&mut p, 160, 4, 16, &format!("{v:5.2} V"), 0xff60, 2);
    text(&mut p, 160, 4, 44, &format!("{i:5.3} A"), 0x47ee, 2);
    text(
        &mut p,
        160,
        5,
        67,
        &format!("SET {set:.2}V {:.0}mA", limit * 1000.),
        0x9e19,
        1,
    );
    p
}

fn voltage(x: f64) -> String {
    if x >= 1. {
        format!("{x:.2}V")
    } else if x >= 0.001 {
        format!("{:.2}mV", x * 1e3)
    } else {
        format!("{:.1}uV", x * 1e6)
    }
}

const LEFT: usize = 44;
const WIDTH: usize = 256;
#[derive(Clone, Copy)]
pub struct SpectrumView {
    pub band: Band,
    /// Horizontal touch position as a fraction of the LCD, or the band centre.
    pub cursor_x: Option<f64>,
}
impl SpectrumView {
    /// Select an actual bin, using the largest visible line if several share a pixel.
    pub fn marker(&self, s: &Spectrum) -> Option<(f64, f64)> {
        let step = (self.band.end_hz - self.band.start_hz) / WIDTH as f64;
        let col = self.cursor_x.map_or(WIDTH as f64 / 2., |x| {
            (x * 320. - LEFT as f64).round().clamp(0., WIDTH as f64)
        });
        let hz = self.band.start_hz + col * step;
        let start = ((self.band.start_hz / s.bin_hz).ceil() as usize).max(1);
        let end = (self.band.end_hz / s.bin_hz).floor() as usize;
        if start > end || end >= s.dbv.len() {
            return None;
        }
        let nearest = ((hz / s.bin_hz).round() as usize).clamp(start, end);
        let mut k = nearest;
        if self.cursor_x.is_some() && step > s.bin_hz {
            let a = (((hz - step / 2.) / s.bin_hz).ceil() as usize).max(start);
            let b = (((hz + step / 2.) / s.bin_hz).ceil() as usize).min(end + 1);
            if let Some(i) = (a..b).max_by(|&i, &j| s.dbv[i].total_cmp(&s.dbv[j])) {
                k = i;
            }
        }
        s.dbv[k]
            .is_finite()
            .then_some((k as f64 * s.bin_hz, s.dbv[k]))
    }
}

/// FFT view on the same RGB565 display as the time trace.
pub fn spectrum_words(s: &Spectrum, view: SpectrumView, name: &str) -> Vec<u16> {
    let band = view.band;
    const TOP: usize = 23;
    const BOTTOM: usize = 173;
    const TRACE: u16 = 0xfeab;
    const LABEL: u16 = 0x97fb;
    let mut p = vec![0x08c4; 320 * 240];
    let span = band.end_hz - band.start_hz;
    let (unit, scale) = if band.end_hz >= 1e7 {
        ("MHz", 1e6)
    } else {
        ("kHz", 1e3)
    };
    let flag = if s.clipped { "CLIP" } else { "10X" };
    text(
        &mut p,
        320,
        5,
        3,
        &format!("FFT  {name}  {flag}  HANN"),
        if s.clipped { 0xfa06 } else { LABEL },
        1,
    );
    text(
        &mut p,
        320,
        222,
        3,
        &format!("BIN {:4.0} Hz", s.bin_hz),
        LABEL,
        1,
    );
    for j in 0..=6 {
        let y = TOP + j * 25;
        p[y * 320 + LEFT..=y * 320 + LEFT + WIDTH].fill(0x2a49);
        text(
            &mut p,
            320,
            4,
            y - 7,
            &format!("{:4}", -(j as i32) * 20),
            0x8cf5,
            1,
        );
    }
    for j in 0..=8 {
        let x = LEFT + j * WIDTH / 8;
        for y in TOP..=BOTTOM {
            p[y * 320 + x] = if j == 4 { 0x342d } else { 0x2a49 };
        }
        if j % 2 == 0 {
            let label = format!("{:.0}", (band.start_hz + j as f64 * span / 8.) / scale);
            text(
                &mut p,
                320,
                (x - 4 * label.len()).min(319 - 8 * label.len()),
                179,
                &label,
                0x8cf5,
                1,
            );
        }
    }
    text(&mut p, 320, 4, 179, unit, LABEL, 1);
    if s.flat {
        text(&mut p, 320, 100, 90, "ADC CODE UNCHANGED", LABEL, 1);
        text(&mut p, 320, 6, 207, "PK  -- dBV      M1  -- dBV", TRACE, 1);
        return p;
    }
    let x_of =
        |hz: f64| (((hz - band.start_hz) / span).clamp(0., 1.) * WIDTH as f64).round() as usize;
    let y_of =
        |db: f64| TOP + (-db.clamp(-120., 0.) * (BOTTOM - TOP) as f64 / 120.).round() as usize;
    // Retain the strongest bin in each LCD column. At narrow spans draw
    // the individual sample positions as dots on the interpolated trace.
    let mut columns = [None; WIDTH + 1];
    for (k, db) in s.bins(band) {
        let col = &mut columns[x_of(k as f64 * s.bin_hz)];
        *col = Some(col.unwrap_or(BOTTOM).min(y_of(db)));
    }
    let mut last = None;
    for (x, y) in columns.into_iter().enumerate() {
        let Some(y) = y else { continue };
        let x = LEFT + x;
        if let Some((x0, y0)) = last {
            let dx: usize = x - x0;
            let steps = dx.max(y.abs_diff(y0));
            for i in 0..steps {
                let a = x0 + (i * dx + steps / 2) / steps;
                let b = (y0 * (steps - i) + y * i + steps / 2) / steps;
                p[b * 320 + a] = TRACE;
            }
        }
        p[y * 320 + x] = TRACE;
        if s.bin_hz * WIDTH as f64 / span > 4. {
            for j in y - 1..=y + 1 {
                p[j * 320 + x - 1..=j * 320 + x + 1].fill(TRACE);
            }
        }
        last = Some((x, y));
    }
    for (label, value, color, row) in [
        ("PK", s.peak(band), TRACE, 199),
        ("M1", view.marker(s), LABEL, 219),
    ] {
        let Some((hz, db)) = value else {
            text(&mut p, 320, 6, row, &format!("{label}  --   dBV"), color, 1);
            continue;
        };
        let x = LEFT + x_of(hz);
        let y = y_of(db);
        if label == "PK" {
            for j in 0..4 {
                let point = (y - 3 - j) * 320 + x;
                p[point - j..=point + j].fill(color)
            }
        } else {
            for j in (TOP..=BOTTOM).step_by(4) {
                p[j * 320 + x] = color;
            }
            for j in 0..=2 {
                for line in [y - j, y + j] {
                    p[line * 320 + x - 2 + j] = color;
                    p[line * 320 + x + 2 - j] = color;
                }
            }
        }
        let volts = voltage(10f64.powf(db / 20.));
        let line = format!("{label} {:8.2} kHz  {db:6.1} dBV  {volts:>8}", hz / 1000.);
        text(&mut p, 320, 6, row, &line, color, 1);
    }
    p
}

#[test]
fn marker_selects_a_recorded_bin_and_keeps_the_visible_peak() {
    let mut s = Spectrum {
        bin_hz: 250.,
        clipped: false,
        flat: false,
        dbv: vec![-100.; 8001],
    };
    s.dbv[4000] = -33.;
    s.dbv[4004] = -22.;
    let mut view = SpectrumView {
        band: Band {
            start_hz: 0.,
            end_hz: 2e6,
        },
        cursor_x: None,
    };
    assert_eq!(view.marker(&s), Some((1e6, -33.)));
    view.cursor_x = Some((LEFT + WIDTH / 2) as f64 / 320.);
    assert_eq!(view.marker(&s), Some((1_001_000., -22.)));
    for x in [0., 1.] {
        view.cursor_x = Some(x);
        let hz = view.marker(&s).unwrap().0;
        assert!(hz > 0. && hz <= view.band.end_hz);
        assert_eq!(spectrum_words(&s, view, "D1.A").len(), 320 * 240);
    }
}
