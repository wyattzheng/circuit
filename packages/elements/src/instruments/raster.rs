//! RGB565 framebuffer produced from the instrument's capture RAM.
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
    let label = |x: f64| {
        if x >= 1. {
            format!("{x:.2}V")
        } else if x >= 0.001 {
            format!("{:.2}mV", x * 1e3)
        } else {
            format!("{:.1}uV", x * 1e6)
        }
    };
    text(
        &mut p,
        320,
        6,
        221,
        &format!("{}/div   {} RMS", label(div), label(rms)),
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
