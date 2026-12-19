use circuit_core::Point;
/// World-space bounds for camera fitting only. Moving the camera never relocates a part.
#[derive(Debug, Clone, Copy)]
pub struct Bounds(pub Point, pub Point);

pub struct Framing {
    pub eye: Point,
    pub target: Point,
}
impl Framing {
    /// Find the narrowest symmetric perspective frustum enclosing every box,
    /// allowing its axis to slide in the image plane. Units match the scene.
    pub fn fit(
        boxes: &[Bounds],
        yaw: f64,
        elevation: f64,
        vertical_fov: f64,
        aspect: f64,
        margin: f64,
    ) -> Self {
        let (s, c) = yaw.sin_cos();
        let (h, r) = elevation.sin_cos();
        let toward = Point(s * r, h, c * r);
        let right = Point(c, 0., -s);
        let up = toward.cross(right);
        let half = (vertical_fov / 2.).tan() * margin;
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        let mut mid = 0.;
        for &Bounds(a, b) in boxes {
            mid += (a + b).dot(toward) * 0.5;
            for x in [a.0, b.0] {
                for y in [a.1, b.1] {
                    for z in [a.2, b.2] {
                        let p = Point(x, y, z);
                        for (j, (axis, k)) in
                            [(right, half * aspect), (up, half)].into_iter().enumerate()
                        {
                            let d = p.dot(toward) * k;
                            min[j] = min[j].min(p.dot(axis) - d);
                            max[j] = max[j].max(p.dot(axis) + d);
                        }
                    }
                }
            }
        }
        mid /= boxes.len() as f64;
        let dist = ((max[0] - min[0]) / aspect).max(max[1] - min[1]) / (2. * half);
        let center = right * ((max[0] + min[0]) / 2.) + up * ((max[1] + min[1]) / 2.);
        Self {
            eye: center + toward * dist,
            target: center + toward * mid,
        }
    }
}

#[test]
fn fits_every_corner_in_landscape_and_portrait() {
    let a = Bounds(Point(-8., -3., 0.), Point(5., 6., 2.));
    for aspect in [0.4, 1., 1.6, 2.1] {
        let f = Framing::fit(&[a], 0.75, 1., 0.5, aspect, 0.9);
        let v = f.eye - f.target;
        let n = v * (1. / v.length());
        let x = Point(0.75_f64.cos(), 0., -0.75_f64.sin());
        for i in [-8., 5.] {
            for j in [-3., 6.] {
                for k in [0., 2.] {
                    let d = f.eye - Point(i, j, k);
                    let size = d.dot(n) * 0.25_f64.tan();
                    assert!(d.dot(x).abs() <= size * aspect * 0.900001);
                    assert!(d.dot(n.cross(x)).abs() <= size * 0.900001);
                }
            }
        }
    }
}
