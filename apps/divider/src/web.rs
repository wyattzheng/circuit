//! Copy-out ABI. Each thread has its own WASM instance. JS copies a slice before
//! the next call that changes that buffer. No callback crosses a numerical step.
use crate::{Kernel, Settings, scene};
use circuit_core::Point;
use circuit_view::Camera;

use std::cell::RefCell;

#[derive(Default)]
struct Browser {
    kernel: Kernel,
    fixed: Vec<f32>,
    moving: Vec<f32>,
    data: Vec<f64>,
}
thread_local! {
    static APP: RefCell<Browser> = RefCell::default();
    static CAMERA: RefCell<Camera> = const {RefCell::new(Camera{
        width:1.,height:1.,pitch:0.,yaw:0.,zoom:1.
    })};
    static PROJECTION: RefCell<[f32;16]> = const {RefCell::new([0.;16])};
}

impl Browser {
    fn update(&mut self, rev: u32, input: Settings) -> circuit_core::Result<()> {
        self.kernel.apply(rev, input)?;
        if self.fixed.is_empty() {
            self.fixed = scene::fixed(&self.kernel)?.vertices;
        }
        let d = scene::dynamic(&self.kernel)?;
        self.moving = d.mesh.vertices;
        let f = self.kernel.frame().ok_or("missing frame")?;
        self.data.clear();
        self.data.extend([
            f.revision as f64,
            f.volts,
            f.amps,
            f.seconds,
            u8::from(f.connected) as f64,
        ]);
        for p in d.anchors {
            self.data.extend([p.0, p.1, p.2]);
        }
        self.data.extend_from_slice(&f.trace);
        Ok(())
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn update(rev: u32, depth_mm: f64, r1: f64, r2: f64, capacitance: f64) -> bool {
    APP.with_borrow_mut(|app| {
        app.update(
            rev,
            Settings {
                depth_mm,
                r1,
                r2,
                capacitance,
            },
        )
        .is_ok()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn length(i: u32) -> usize {
    APP.with_borrow(|a| match i {
        0 => a.fixed.len(),
        1 => a.moving.len(),
        _ => a.data.len(),
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn address(i: u32) -> usize {
    APP.with_borrow(|a| match i {
        0 => a.fixed.as_ptr() as usize,
        1 => a.moving.as_ptr() as usize,
        _ => a.data.as_ptr() as usize,
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn camera(yaw: f64, pitch: f64, width: f64, height: f64, zoom: f64) -> *const f32 {
    let c = Camera {
        yaw,
        pitch,
        width,
        height,
        zoom,
    };
    let m = c.matrix();
    CAMERA.set(c);
    PROJECTION.with_borrow_mut(|p| {
        *p = m;
        p.as_ptr()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn project(x: f64, y: f64, z: f64) -> *const f32 {
    let xy = CAMERA.with_borrow(|c| c.project(Point(x, y, z)));
    PROJECTION.with_borrow_mut(|p| {
        p[..2].copy_from_slice(&xy);
        p.as_ptr()
    })
}
