//! Bind physical instances to reusable rendering primitives. Nothing here stamps the circuit.
use crate::{
    Kernel,
    bench::{BOARD, PITCH, hole},
};
use circuit_core::{Point as P, Result};
use circuit_view::Mesh;

const Y: P = P(0., 1., 0.);
const X: P = P(1., 0., 0.);
const RED: u32 = 0xc83225;
const BLACK: u32 = 0x232830;
const BLUE: u32 = 0x155de5;
const METAL: u32 = 0x02_bbc1c4;
const PLASTIC: u32 = 0xf7f5ed;
const INK: u32 = 0x6e7477;

fn rail(col: i32, slot: i32) -> P {
    P(hole(col, 'a').0, 0., slot as f64 * PITCH)
}
fn opening(m: &mut Mesh, p: P) {
    // Shallow bevel, then the dark interior and the two spring edges.
    let corners = [
        P(-1., 0., -1.),
        P(1., 0., -1.),
        P(1., 0., 1.),
        P(-1., 0., 1.),
    ];
    for i in 0..4 {
        let a = corners[i];
        let b = corners[(i + 1) % 4];
        m.quad(
            [
                p + a * 0.78 + Y * 0.17,
                p + b * 0.78 + Y * 0.17,
                p + b * 0.52 + Y * 0.02,
                p + a * 0.52 + Y * 0.02,
            ],
            0xc4c1b9,
        );
    }
    m.slab(p + Y * 0.025, 1.07, 1.07, 0x343536);
    m.slab(p + Y * 0.032 - X * 0.37, 0.12, 0.95, 0x847967);
}

fn breadboard(m: &mut Mesh) {
    m.block(BOARD - Y * 4.2, P(84., 7.3, 53.), 1., 0xe0dcd1);
    for (z, d) in [(-21.5, 9.35), (-9.2, 14.8), (9.2, 14.8), (21.5, 9.35)] {
        m.block(BOARD + P(0., -2., z), P(83.8, 4., d), 0.55, PLASTIC);
    }
    m.slab(BOARD - Y * 0.53, 82., 3.5, 0xb8b5af);
    for col in 39..=68 {
        for row in 'a'..='j' {
            opening(m, hole(col, row));
        }
        for slot in [-9, -8, 8, 9] {
            opening(m, rail(col, slot));
        }
        if col % 5 == 0 {
            let x = hole(col, 'a').0;
            for z in [-15.62, 15.62] {
                m.digit(P(x - 0.38, 0.03, z), col as usize / 10, 0.47, INK);
                m.digit(P(x + 0.38, 0.03, z), col as usize % 10, 0.47, INK);
            }
        }
    }
    for (z, color) in [(-24.9, RED), (-18.28, BLUE), (18.28, RED), (24.9, BLUE)] {
        m.slab(BOARD + P(0., 0.03, z), 76., 0.28, color);
        for dx in [-39.56, 39.56] {
            let pos = BOARD + P(dx, 0.03, z * 0.97);
            m.slab(pos, 1.48, 0.28, color);
            if color == RED {
                m.slab(pos, 0.28, 1.48, color);
            }
        }
    }
}

fn supply(m: &mut Mesh, p: P, volts: f64) {
    m.block(p, P(35., 15.6, 47.), 2.2, 0x303742);
    m.block(p + Y * 7.9, P(34., 1.8, 46.), 0.7, 0x444c56);
    m.block(p + P(0., 8.8, -10.), P(28., 1.2, 12.5), 0.5, 0x191e22);
    m.slab(p + P(0., 9.43, -10.), 26., 10.6, 0x182627);
    let centivolts = (volts * 100.).round() as usize;
    let glow = 0x03_90f5be;
    for (x, digit) in [
        (-8., centivolts / 100 % 10),
        (-1.8, centivolts / 10 % 10),
        (3., centivolts % 10),
    ] {
        m.digit(p + P(x, 9.48, -10.), digit, 2.82, glow);
    }
    m.slab(p + P(-5.3, 9.48, -7.3), 0.62, 0.62, glow);
    for s in [-1., 1.] {
        m.cylinder(
            p + P(9., 9.5, -7.3),
            p + P(9. + s * 1.3, 9.5, -10.5),
            0.17,
            glow,
        );
    }
    for i in -5..=5 {
        m.block(
            p + P(i as f64 * 2., 8.76, -19.5),
            P(1.12, 0.32, 3.),
            0.15,
            0x20262b,
        );
    }
    for (z, slot, color) in [(2., -9, RED), (14., 9, BLACK)] {
        let post = p + P(7., 8.8, z);
        m.cylinder(post, post + Y * 1.6, 4.6, 0x191b20);
        m.cylinder(post + Y * 1.6, post + Y * 4., 3.8, color);
        m.cylinder(post + Y * 4., post + Y * 4.7, 2.2, METAL);
        m.cylinder(post + Y * 4.7, post + Y * 9., 1.85, color);
        let end = rail(40, slot);
        m.curve(
            [
                post + Y * 9.,
                post + P(6., 25., z.signum() * 5.),
                end + P(-5., 19., 0.),
                end + Y * 4.,
            ],
            0.88,
            color,
        );
        m.block(end + Y * 2., P(2.2, 5., 2.2), 0.23, color);
        let sign = post - X * 12.;
        m.slab(sign + Y * 0.1, 3.6, 0.55, PLASTIC);
        if color == RED {
            m.slab(sign + Y * 0.1, 0.55, 3.6, PLASTIC)
        }
    }
}

/// Everything fixed stays in one GPU buffer for the life of this experiment.
pub fn fixed(k: &Kernel) -> Result<Mesh> {
    let mut m = Mesh::default();
    let at = |id: &str| {
        k.solver()
            .and_then(|s| s.circuit().get(id))
            .map(|p| p.at)
            .ok_or("missing instance")
    };
    m.slab(P(0., -7.92, 0.), 1800., 1800., 0x01_d1ac81);
    breadboard(&mut m);
    supply(&mut m, at("supply")?, k.frame().ok_or("no frame")?.supply);
    let bridge = |m: &mut Mesh, a: P, b: P, h: f64, r: f64, color: u32| {
        m.curve([a, a + Y * h, b + Y * h, b], r, color);
    };
    bridge(&mut m, hole(57, 'e'), hole(57, 'f'), 6.5, 0.48, 0xe68821);
    bridge(&mut m, hole(64, 'i'), rail(64, 9), 6.5, 0.53, BLACK);
    bridge(&mut m, hole(59, 'i'), rail(59, 9), 6.5, 0.53, BLACK);
    Ok(m)
}

fn resistor(m: &mut Mesh, a: P, ohms: f64) -> P {
    let mid = a + X * (PITCH * 3.5) + Y * 2.26;
    for sign in [-1., 1.] {
        let end = mid + X * (sign * PITCH * 3.5);
        m.curve(
            [
                end - Y * 2.5,
                end + Y * 0.32,
                end - X * sign,
                mid + X * sign * 3.,
            ],
            0.25,
            METAL,
        );
    }
    let palette = [
        0x222126, 0x73371c, 0xd53c23, 0xec7c18, 0xf7cf44, 0x248648, 0x155195, 0x7039a4, 0x868587,
        0xeeeeee,
    ];
    let exponent = (ohms.log10().floor() as i32 - 1).clamp(0, 9);
    let digits = (ohms / 10_f64.powi(exponent)).round() as usize;
    let mut section = |a: f64, b: f64, r: f64, col| m.cylinder(mid + X * a, mid + X * b, r, col);
    section(-3.46, 3.46, 1.24, 0xe3c18a);
    for side in [-1., 1.] {
        section(side * 2.18, side * 3.32, 1.38, 0xe3c18a);
        section(side * 3.3, side * 3.68, 1.04, 0xdab57d);
    }
    for (x, r, col) in [
        (-2.6, 1.39, palette[digits / 10 % 10]),
        (-1.25, 1.26, palette[digits % 10]),
        (0.06, 1.26, palette[exponent as usize]),
        (2.56, 1.39, 0x02_c59b40),
    ] {
        section(x - 0.26, x + 0.26, r, col);
    }
    mid
}

pub struct Dynamic {
    pub mesh: Mesh,
    /// Pin, upper resistor, lower resistor and capacitor.
    pub anchors: [P; 4],
}

pub fn dynamic(k: &Kernel) -> Result<Dynamic> {
    let mut m = Mesh::default();
    let at = |id: &str| {
        k.solver()
            .and_then(|s| s.circuit().get(id))
            .map(|p| p.at)
            .ok_or("missing instance")
    };
    let settings = k.frame().ok_or("no frame")?.settings;
    let r1 = resistor(&mut m, at("R1")?, settings.r1);
    let r2 = resistor(&mut m, at("R2")?, settings.r2);
    let lead = at("C1")?;
    let cap = lead + X * PITCH;
    for p in [lead, lead + X * (2. * PITCH)] {
        m.cylinder(p, p + Y * 3., 0.22, METAL);
    }
    m.cylinder(cap + Y * 1.6, cap + Y * 10.3, 3.27, 0x16494a);
    m.cylinder(cap + Y * 1.85, cap + Y * 2.4, 3.32, 0x113334);
    m.cylinder(cap + Y * 10.3, cap + Y * 10.55, 2.93, METAL);
    for side in [-1., 1.] {
        let v = P(1.65, 0., side * 1.65);
        m.cylinder(cap + Y * 10.55 - v, cap + Y * 10.55 + v, 0.085, 0x696f70);
    }
    let tip = at("blue")?;
    let head = tip + Y * 7.;
    let start = rail(43, -9);
    m.block(start + Y * 2.75, P(2.3, 5.5, 2.3), 0.2, BLUE);
    m.cylinder(tip, head, 0.32, METAL);
    m.block(head, P(2.4, 5.4, 2.4), 0.21, BLUE);
    m.curve(
        [
            start + Y * 5.4,
            start + P(1., 21., -2.),
            head + P(-2., 14., 1.),
            head + Y * 2.6,
        ],
        0.68,
        BLUE,
    );
    Ok(Dynamic {
        mesh: m,
        anchors: [head, r1 + Y, r2 + Y, cap + Y * 10.5],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn geometry_has_finite_normals_and_tracks_the_exposed_tip() -> Result<()> {
        let mut k = Kernel::default();
        k.apply(1, Default::default())?;
        let a = dynamic(&k)?;
        assert!(fixed(&k)?.vertices.iter().all(|x| x.is_finite()));
        assert!(a.mesh.vertices.iter().all(|x| x.is_finite()));
        k.apply(
            2,
            crate::Settings {
                depth_mm: -6.,
                ..Default::default()
            },
        )?;
        let b = dynamic(&k)?;
        assert_eq!(b.anchors[0] - a.anchors[0], Y * 10.);
        assert_eq!(&b.anchors[1..], &a.anchors[1..]);
        Ok(())
    }
}
