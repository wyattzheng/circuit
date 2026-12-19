use circuit_core::Point as P;
use std::f64::consts::TAU;

/// Interleaved position, unit normal and sRGB. The high byte selects the material.
#[derive(Default)]
pub struct Mesh {
    pub vertices: Vec<f32>,
}

const X: P = P(1., 0., 0.);
const Y: P = P(0., 1., 0.);
const Z: P = P(0., 0., 1.);

fn unit(p: P) -> P {
    p * (1. / p.length())
}
fn reference(n: P) -> P {
    if n.1.abs() < 0.9 { Y } else { X }
}

impl Mesh {
    fn vertex(&mut self, p: P, n: P, rgb: u32) {
        let byte = |shift: u32| ((rgb >> shift) & 255) as f32 / 255.;
        self.vertices.extend_from_slice(&[
            p.0 as f32,
            p.1 as f32,
            p.2 as f32,
            n.0 as f32,
            n.1 as f32,
            n.2 as f32,
            byte(16),
            byte(8),
            byte(0),
            (rgb >> 24) as f32,
        ]);
    }
    fn face(&mut self, p: [P; 4], normals: [P; 4], color: u32) {
        for k in [0, 1, 2, 0, 2, 3] {
            self.vertex(p[k], normals[k], color);
        }
    }
    pub fn quad(&mut self, p: [P; 4], color: u32) {
        let n = unit((p[1] - p[0]).cross(p[2] - p[0]));
        self.face(p, [n; 4], color);
    }
    pub fn slab(&mut self, center: P, width: f64, depth: f64, color: u32) {
        let x = X * (width * 0.5);
        let z = Z * (depth * 0.5);
        self.face(
            [
                center - x - z,
                center - x + z,
                center + x + z,
                center + x - z,
            ],
            [Y; 4],
            color,
        );
    }
    /// A solid enclosure with a chamfer and smooth corner normals.
    pub fn block(&mut self, c: P, size: P, r: f64, color: u32) {
        let s = size * 0.5;
        let h = P(s.0 - r, s.1 - r, s.2 - r);
        for (n, u, v) in [(X, Y, Z), (Y, Z, X), (Z, X, Y)] {
            for side in [-1., 1.] {
                let map = |x: f64, y: f64| {
                    let p = n * (side * s.dot(n)) + u * x + v * y;
                    if r <= 0. {
                        return (c + p, n * side);
                    }
                    let q = P(
                        p.0.clamp(-h.0, h.0),
                        p.1.clamp(-h.1, h.1),
                        p.2.clamp(-h.2, h.2),
                    );
                    let normal = unit(p - q);
                    (c + q + normal * r, normal)
                };
                let cuts = |d: f64| {
                    if r == 0. {
                        vec![-d, d]
                    } else {
                        vec![-d, -d + r, d - r, d]
                    }
                };
                let xs = cuts(s.dot(u));
                let ys = cuts(s.dot(v));
                for x in xs.windows(2) {
                    for y in ys.windows(2) {
                        let q = [
                            map(x[0], y[0]),
                            map(x[1], y[0]),
                            map(x[1], y[1]),
                            map(x[0], y[1]),
                        ];
                        self.face(q.map(|a| a.0), q.map(|a| a.1), color);
                    }
                }
            }
        }
    }
    pub fn cylinder(&mut self, a: P, b: P, r: f64, color: u32) {
        self.tube(&[a, b], r, color);
    }
    /// Sweep circular sections along a path. Transport the local frame across bends.
    pub fn tube(&mut self, path: &[P], r: f64, color: u32) {
        if path.len() < 2 {
            return;
        }
        const N: usize = 16;
        let last = path.len() - 1;
        let start = unit(path[1] - path[0]);
        let mut axis = reference(start);
        let mut prev = [P::ZERO; N];
        for (k, &p) in path.iter().enumerate() {
            let dir = unit(path[(k + 1).min(last)] - path[k.saturating_sub(1)]);
            axis = unit(axis - dir * axis.dot(dir));
            let other = dir.cross(axis);
            let norms: [P; N] = std::array::from_fn(|j| {
                let (sin, cos) = (j as f64 * TAU / N as f64).sin_cos();
                axis * cos + other * sin
            });
            for i in 0..N {
                let j = (i + 1) % N;
                let a = p + norms[i] * r;
                let b = p + norms[j] * r;
                if k > 0 {
                    let q = path[k - 1];
                    self.face(
                        [q + prev[i] * r, q + prev[j] * r, b, a],
                        [prev[i], prev[j], norms[j], norms[i]],
                        color,
                    );
                }
                if k == 0 || k == last {
                    let n = dir * if k == 0 { -1. } else { 1. };
                    for v in [p, a, b] {
                        self.vertex(v, n, color)
                    }
                }
            }
            prev = norms;
        }
    }
    pub fn curve(&mut self, [a, b, c, d]: [P; 4], radius: f64, color: u32) {
        let path = (0..=24)
            .map(|i| {
                let t = i as f64 / 24.;
                let u = 1. - t;
                a * (u * u * u) + b * (3. * u * u * t) + c * (3. * u * t * t) + d * (t * t * t)
            })
            .collect::<Vec<_>>();
        self.tube(&path, radius, color);
    }
    /// Seven-segment markings on a horizontal surface.
    pub fn digit(&mut self, c: P, d: usize, scale: f64, ink: u32) {
        let bits = [63, 6, 91, 79, 102, 109, 125, 7, 127, 111][d];
        for (k, (x, z)) in [
            (0., -1.),
            (0.5, -0.5),
            (0.5, 0.5),
            (0., 1.),
            (-0.5, 0.5),
            (-0.5, -0.5),
            (0., 0.),
        ]
        .into_iter()
        .enumerate()
        {
            if bits & (1 << k) != 0 {
                let (w, h) = if x == 0. { (0.94, 0.16) } else { (0.16, 0.89) };
                self.slab(c + P(x, 0., z) * scale, w * scale, h * scale, ink);
            }
        }
    }
}
