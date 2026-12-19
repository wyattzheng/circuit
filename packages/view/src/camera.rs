use circuit_core::Point;

pub struct Camera {
    pub yaw: f64,
    pub pitch: f64,
    pub width: f64,
    pub height: f64,
    pub zoom: f64,
}
impl Camera {
    /// Column-major transform shared by the GPU and projected controls.
    pub fn matrix(&self) -> [f32; 16] {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let scale = self.zoom * (self.width / 166.).min(self.height / 98.);
        let right = Point(cy, 0., -sy) * (2. * scale / self.width);
        let up = Point(-sy * sp, cp, -cy * sp) * (2. * scale / self.height);
        let near = Point(sy * cp, sp, cy * cp) * (-1. / 180.);
        [
            right.0, up.0, near.0, 0., right.1, up.1, near.1, 0., right.2, up.2, near.2, 0., 0.,
            0., 0., 1.,
        ]
        .map(|v| v as f32)
    }
    pub fn project(&self, at: Point) -> [f32; 2] {
        let m = self.matrix();
        let coord = |n: usize| m[n] * at.0 as f32 + m[n + 4] * at.1 as f32 + m[n + 8] * at.2 as f32;
        [
            (1. + coord(0)) * 0.5 * self.width as f32,
            (1. - coord(1)) * 0.5 * self.height as f32,
        ]
    }
}

#[test]
fn camera_places_origin_in_center_and_preserves_up() {
    let c = Camera {
        yaw: 0.35,
        pitch: 0.8,
        width: 1000.,
        height: 600.,
        zoom: 1.,
    };
    assert_eq!(c.project(Point::ZERO), [500., 300.]);
    assert!(c.project(Point(0., 1., 0.))[1] < 300.);
}
